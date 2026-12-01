//! The sign-in provider in front of the Client API: Cloudflare Access, or an OpenID Connect provider (`oidc`).
//! Either sends every signed-in request with a JWT signed by the provider's keys: Access in
//! `Cf-Access-Jwt-Assertion`, an OIDC provider in the header its setting names. The node checks the signature
//! (RS256 only), the audience, the issuer, and the validity period on every request, the same way for both, so a
//! missing or wrong setup fails closed.
use agency_core::config::AccessConfig;
use agency_core::oidc_config::{is_https_url, OidcConfig, DEFAULT_TOKEN_HEADER};
use agency_core::ports::Clock;
use async_trait::async_trait;
use jsonwebtoken::{Algorithm, DecodingKey, Validation};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Clock skew allowed on `exp` and `nbf`.
const SKEW_SECONDS: i64 = 60;
/// Certs are fetched again for an unknown key id at most this often.
const REFETCH_SECONDS: i64 = 60;
/// After a fetch that failed, the next unknown key id tries again after this long: a node started before its
/// network was up must not refuse every sign-in for a whole `REFETCH_SECONDS`.
pub const RETRY_SECONDS: i64 = 5;
/// How many unknown key ids the log names for one key set, each once; any beyond are refused without a line until
/// the next fetch that succeeds.
const LOGGED_KEY_IDS: usize = 32;

/// Whether the Access settings have the expected shape. A malformed setting is treated as no setting.
pub fn is_valid_config(config: &AccessConfig) -> bool {
    check_config(config).is_ok()
}

/// Why the Access settings cannot be used, naming the field (`access.audience`), in words for the owner.
/// `appId` is not checked here: a malformed one only turns the app's sign-in off.
pub fn check_config(config: &AccessConfig) -> Result<(), String> {
    let is_label = |label: &str| {
        !label.is_empty()
            && label.len() <= 63
            && label
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            && !label.starts_with('-')
            && !label.ends_with('-')
    };
    let is_host = |host: &str| host.contains('.') && host.split('.').all(is_label);
    let team = config.team_domain.strip_suffix(".cloudflareaccess.com");
    let is_audience = config.audience.len() == 64
        && config
            .audience
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
    let is_email = config
        .owner_email
        .split_once('@')
        .is_some_and(|(user, domain)| !user.is_empty() && is_host(domain));
    let field = |name: &str, what: &str| Err(format!("access.{name} {what}"));
    if !is_host(&config.public_host) {
        return field("publicHost", "is not a host name");
    }
    if !team.is_some_and(is_label) {
        return field("teamDomain", "is not <team name>.cloudflareaccess.com");
    }
    if !is_audience {
        return field("audience", "is not 64 lowercase hex characters");
    }
    if !is_email {
        return field("ownerEmail", "is not an email address");
    }
    Ok(())
}

/// Where the provider's documents come from: the key set (Access's `https://<team domain>/cdn-cgi/access/certs`,
/// an OIDC provider's `jwks_uri`) and an OIDC provider's discovery document, each a JSON document at an `https`
/// address.
#[async_trait]
pub trait CertSource: Send + Sync {
    async fn certs(&self, url: &str) -> Result<Value, String>;
}

pub struct HttpCerts(reqwest::Client);

impl HttpCerts {
    pub fn new() -> reqwest::Result<Self> {
        Self::build(None)
    }

    /// Like `new`, and also trusting the certificate `root_der` (DER) as a root: for a test issuer on a
    /// loopback address, whose certificate no public root signed. The node itself never calls it.
    pub fn trusting(root_der: &[u8]) -> reqwest::Result<Self> {
        Self::build(Some(reqwest::Certificate::from_der(root_der)?))
    }

    fn build(extra_root: Option<reqwest::Certificate>) -> reqwest::Result<Self> {
        let mut client = reqwest::Client::builder()
            .user_agent(crate::USER_AGENT)
            // Others choose where this node sends (team places, invite links, team domains); a
            // redirect would send its requests, and their headers, somewhere else.
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(10));
        if let Some(root) = extra_root {
            client = client.add_root_certificate(root);
        }
        Ok(Self(client.build()?))
    }
}

#[async_trait]
impl CertSource for HttpCerts {
    async fn certs(&self, url: &str) -> Result<Value, String> {
        let response = self
            .0
            .get(url)
            .send()
            .await
            .map_err(|error| error.to_string())?;
        let response = response
            .error_for_status()
            .map_err(|error| error.to_string())?;
        response.json().await.map_err(|error| error.to_string())
    }
}

/// RSA keys from a JWKS document, by key id.
pub fn keys_from_jwks(jwks: &Value) -> HashMap<String, DecodingKey> {
    let keys = jwks["keys"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let rsa = keys
        .iter()
        .filter(|key| key["kty"] == "RSA")
        .filter_map(|key| {
            let kid = key["kid"].as_str()?.to_owned();
            let decoding =
                DecodingKey::from_rsa_components(key["n"].as_str()?, key["e"].as_str()?).ok()?;
            Some((kid, decoding))
        });
    rsa.collect()
}

/// Who the owner is: Access names it by email (Access checks the address), an OIDC setting by the issuer's
/// subject.
#[derive(Clone, Debug)]
enum Owner {
    Email(String),
    Subject(String),
}

/// What the node checks a sign-in against: Access's setting or an OIDC provider's, in one form.
#[derive(Clone, Debug)]
pub struct Provider {
    public_host: String,
    issuer: String,
    audience: String,
    owner: Owner,
    /// Whether an email in a token is taken as the provider's word without `email_verified`: Access checks
    /// the address itself; an OIDC provider may let people type their own.
    is_email_trusted: bool,
    /// The key set's address, or none when it is read from the issuer's discovery document.
    keys_url: Option<String>,
    token_header: String,
    /// Whether the header is `Authorization`, read as `Bearer <token>`.
    is_bearer: bool,
    email_claim: String,
    /// The Access setting, for what only Access has (the app sign-in handoff).
    access: Option<AccessConfig>,
    /// `Access` or `OIDC`, as the node's messages name the provider.
    name: &'static str,
}

impl Provider {
    pub fn access(config: AccessConfig) -> Self {
        Self {
            public_host: config.public_host.clone(),
            issuer: format!("https://{}", config.team_domain),
            audience: config.audience.clone(),
            owner: Owner::Email(config.owner_email.clone()),
            is_email_trusted: true,
            keys_url: Some(format!(
                "https://{}/cdn-cgi/access/certs",
                config.team_domain
            )),
            token_header: crate::handoff::ACCESS_HEADER.to_owned(),
            is_bearer: false,
            email_claim: "email".to_owned(),
            access: Some(config),
            name: "Access",
        }
    }

    pub fn oidc(config: &OidcConfig) -> Self {
        let token_header = config.token_header();
        Self {
            public_host: config.public_host.clone(),
            issuer: config.issuer.clone(),
            audience: config.audience.clone(),
            owner: Owner::Subject(config.owner_subject.clone()),
            is_email_trusted: false,
            keys_url: config.keys_url.clone(),
            is_bearer: token_header == DEFAULT_TOKEN_HEADER,
            token_header,
            email_claim: config.email_claim().to_owned(),
            access: None,
            name: "OIDC",
        }
    }

    /// `Access` or `OIDC`.
    pub fn name(&self) -> &'static str {
        self.name
    }

    /// The host name requests from outside name.
    pub fn public_host(&self) -> &str {
        &self.public_host
    }

    /// Whether `identity` is the owner's: Access's sign-in of the owner's email (in any case), or an OIDC
    /// token of the issuer (checked before) whose subject is the owner's.
    pub fn is_owner(&self, identity: &Identity) -> bool {
        match &self.owner {
            Owner::Email(owner) => identity
                .email
                .as_deref()
                .is_some_and(|email| email.eq_ignore_ascii_case(owner)),
            Owner::Subject(owner) => identity.subject.as_deref() == Some(owner.as_str()),
        }
    }

    /// The Access setting, when the provider is Access.
    pub fn access_config(&self) -> Option<&AccessConfig> {
        self.access.as_ref()
    }

    /// The token a request carries in the provider's header: `Bearer <token>` in `Authorization`, the whole
    /// value in any other header.
    pub fn token<'a>(&self, headers: &'a axum::http::HeaderMap) -> Option<&'a str> {
        let value = headers.get(self.token_header.as_str())?.to_str().ok()?;
        if !self.is_bearer {
            return Some(value);
        }
        let (scheme, token) = value.split_once(' ')?;
        scheme
            .eq_ignore_ascii_case("bearer")
            .then(|| token.trim())
            .filter(|token| !token.is_empty())
    }
}

/// Who the provider let in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identity {
    /// The email a guest is matched by: from Access, or from an OIDC token whose provider says it verified it.
    pub email: Option<String>,
    /// The subject at the issuer (`sub`).
    pub subject: Option<String>,
    /// Whether the token named an email that is left out above because the provider did not say it verified it.
    pub has_unverified_email: bool,
}

enum Check {
    Passed(Identity),
    /// The token names a key id the fetched key set does not have.
    UnknownKey(String),
    Failed(String),
}

/// Why a sign-in token was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The token itself fails: none, unreadable, a wrong signature, audience, issuer or time.
    Failed(String),
    /// Signed by a key the provider does not publish, even after fetching its keys again: the browser's sign-in
    /// is one the node cannot check, and signing in again gives a token it can. `is_new` is true the first time
    /// this key id is refused, for the log to say it once.
    UnknownKey { key_id: String, is_new: bool },
    /// The provider's keys cannot be read now, so nothing can be checked. The reason is the fetch's error when this
    /// request tried one, and none when a fetch failed a moment ago and was not tried again.
    NoKeys(Option<String>),
}

/// The keys fetched last, when, and the key ids the log has named.
#[derive(Default)]
struct KeySet {
    by_id: HashMap<String, DecodingKey>,
    fetched_at: Option<i64>,
    failed_at: Option<i64>,
    logged: HashSet<String>,
}

pub struct SignInVerifier {
    provider: Provider,
    source: Arc<dyn CertSource>,
    clock: Arc<dyn Clock>,
    keys: Mutex<KeySet>,
    /// Held while the keys are fetched again: a request with an unknown key id waits for the fetch another
    /// one started, instead of being refused by the key set that fetch is replacing.
    fetching: tokio::sync::Mutex<()>,
}

impl SignInVerifier {
    pub fn new(provider: Provider, source: Arc<dyn CertSource>, clock: Arc<dyn Clock>) -> Self {
        Self {
            provider,
            source,
            clock,
            keys: Mutex::new(KeySet::default()),
            fetching: tokio::sync::Mutex::new(()),
        }
    }

    pub fn provider(&self) -> &Provider {
        &self.provider
    }

    fn check_claims(&self, claims: &serde_json::Map<String, Value>) -> Result<Identity, String> {
        let now = self.clock.now().unix_timestamp();
        let audiences = match claims.get("aud") {
            Some(Value::Array(all)) => all.iter().filter_map(Value::as_str).collect(),
            Some(Value::String(one)) => vec![one.as_str()],
            _ => vec![],
        };
        if !audiences.contains(&self.provider.audience.as_str()) {
            return Err("wrong audience".into());
        }
        if claims.get("iss").and_then(Value::as_str) != Some(self.provider.issuer.as_str()) {
            return Err("wrong issuer".into());
        }
        // A time claim that is there must be an integer: a string, a float, null, or an object never passes
        // as "no limit".
        let time = |name: &str| match claims.get(name) {
            None => Ok(None),
            Some(value) => value
                .as_i64()
                .map(Some)
                .ok_or_else(|| format!("{name} is not an integer")),
        };
        if time("exp")?.is_none_or(|exp| exp + SKEW_SECONDS < now) {
            return Err("expired".into());
        }
        if time("nbf")?.is_some_and(|nbf| nbf - SKEW_SECONDS > now) {
            return Err("not valid yet".into());
        }
        let named = claims
            .get(&self.provider.email_claim)
            .and_then(Value::as_str)
            .map(str::to_owned);
        // An OIDC provider may let people type their own address, so its email names a guest only when the
        // token says the provider verified it (`email_verified` true); whoever registered a guest's address
        // there would otherwise be that guest. Access checks the address itself.
        let is_verified = self.provider.is_email_trusted
            || claims
                .get("email_verified")
                .is_some_and(|verified| verified == &Value::Bool(true) || verified == "true");
        Ok(Identity {
            has_unverified_email: named.is_some() && !is_verified,
            email: named.filter(|_| is_verified),
            subject: claims.get("sub").and_then(Value::as_str).map(str::to_owned),
        })
    }

    fn check(&self, token: &str) -> Check {
        let Ok(header) = jsonwebtoken::decode_header(token) else {
            return Check::Failed("unreadable token".into());
        };
        // A token in another algorithm, or one that names no key, cannot pass whatever keys are fetched: it fails
        // here, and fetches nothing.
        if header.alg != Algorithm::RS256 {
            return Check::Failed("not RS256".into());
        }
        let Some(key_id) = header.kid else {
            return Check::Failed("the token names no signing key".into());
        };
        let keys = self.key_set();
        let Some(key) = keys.by_id.get(&key_id) else {
            return Check::UnknownKey(key_id);
        };
        // Only RS256: a token in any other algorithm (such as HS256 keyed with the public key) fails.
        let mut validation = Validation::new(Algorithm::RS256);
        validation.validate_exp = false;
        validation.validate_aud = false;
        validation.required_spec_claims.clear();
        match jsonwebtoken::decode::<serde_json::Map<String, Value>>(token, key, &validation) {
            Ok(data) => self
                .check_claims(&data.claims)
                .map_or_else(Check::Failed, Check::Passed),
            Err(_) => Check::Failed("the signature does not match".into()),
        }
    }

    /// The key set's address: the one the setting names, else the `jwks_uri` of the issuer's discovery
    /// document, which must name that same issuer and an `https` key set as the issuer is.
    async fn keys_url(&self) -> Result<String, String> {
        if let Some(url) = &self.provider.keys_url {
            return Ok(url.clone());
        }
        let discovery = format!(
            "{}/.well-known/openid-configuration",
            self.provider.issuer.trim_end_matches('/')
        );
        let document = self.source.certs(&discovery).await?;
        // OpenID Connect Discovery 1.0, 4.3: the document names the issuer it was asked for, exactly.
        if document["issuer"].as_str() != Some(self.provider.issuer.as_str()) {
            return Err("the discovery document names another issuer".into());
        }
        let url = document["jwks_uri"]
            .as_str()
            .ok_or("the discovery document names no jwks_uri")?;
        if !is_https_url(url) {
            return Err(
                "the discovery document's jwks_uri is not https://<host>[:<port>][/<path>]".into(),
            );
        }
        Ok(url.to_owned())
    }

    fn key_set(&self) -> std::sync::MutexGuard<'_, KeySet> {
        self.keys
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Fetches the keys again, unless they were fetched in the last `REFETCH_SECONDS`, or a fetch failed in the
    /// last `RETRY_SECONDS` (`Err(None)`). Called with `fetching` held.
    async fn refetch(&self) -> Result<(), Option<String>> {
        let now = self.clock.now().unix_timestamp();
        {
            let keys = self.key_set();
            if keys.fetched_at.is_some_and(|at| now - at < REFETCH_SECONDS) {
                return Ok(());
            }
            if keys.failed_at.is_some_and(|at| now - at < RETRY_SECONDS) {
                return Err(None);
            }
        }
        let fetched = match self.keys_url().await {
            Ok(url) => self.source.certs(&url).await,
            Err(error) => Err(error),
        };
        // A set with no key the node can use is a fetch that failed: taken as read, it would answer every sign-in
        // with the 401 that drops the browser's sign-in, until the next fetch a minute on.
        let fetched = fetched.map(|jwks| keys_from_jwks(&jwks)).and_then(|by_id| {
            if by_id.is_empty() {
                Err("the key set has no RS256 key".to_owned())
            } else {
                Ok(by_id)
            }
        });
        let mut keys = self.key_set();
        match fetched {
            Ok(by_id) => {
                keys.by_id = by_id;
                keys.fetched_at = Some(now);
                keys.failed_at = None;
                // The log names again the key ids unknown to this set, so ids sent to fill the list before cannot keep
                // a later one out of it.
                keys.logged.clear();
                Ok(())
            }
            Err(error) => {
                // From when it failed: a fetch that waited out its timeout is not followed by another at once.
                keys.failed_at = Some(self.clock.now().unix_timestamp());
                Err(Some(error))
            }
        }
    }

    /// A key id still unknown after the keys were fetched again, and whether the log has not named it yet. A key id
    /// that is not one a provider would write is named as malformed, so no text of the token reaches the log.
    fn unknown_key(&self, key_id: String) -> Refusal {
        let is_plain = (1..=64).contains(&key_id.len())
            && key_id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
        let key_id = if is_plain {
            key_id
        } else {
            "(malformed)".into()
        };
        let mut keys = self.key_set();
        let is_new = keys.logged.len() < LOGGED_KEY_IDS && keys.logged.insert(key_id.clone());
        Refusal::UnknownKey { key_id, is_new }
    }

    /// Checks a sign-in token. An unknown key id fetches the keys again (keys rotate), once for all the requests
    /// that wait on it.
    pub async fn verify(&self, token: Option<&str>) -> Result<Identity, Refusal> {
        let name = self.provider.name;
        let token = token.ok_or_else(|| Refusal::Failed(format!("no {name} token")))?;
        match self.check(token) {
            Check::Passed(identity) => return Ok(identity),
            Check::Failed(reason) => return Err(Refusal::Failed(reason)),
            Check::UnknownKey(_) => {}
        }
        // A request that waited here for another one's fetch is not fetched for again: `refetch` holds to its limits,
        // and the check after it reads the keys that fetch put in place.
        let _fetching = self.fetching.lock().await;
        self.refetch().await.map_err(|error| {
            Refusal::NoKeys(error.map(|error| format!("cannot fetch the {name} certs: {error}")))
        })?;
        match self.check(token) {
            Check::Passed(identity) => Ok(identity),
            Check::Failed(reason) => Err(Refusal::Failed(reason)),
            Check::UnknownKey(key_id) => Err(self.unknown_key(key_id)),
        }
    }
}
