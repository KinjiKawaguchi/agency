#![allow(dead_code)]
//! The parts of a sign-in a test stands in for: the browser, the node, and the store.
use super::{
    ME,
    server::{Server, response},
};
use desktop_client::{
    NodeOrigin, Token,
    signin::{Browser, SignInError, StoreError, TokenKey, TokenStore},
};
use std::{
    collections::HashMap,
    io::{Read, Write},
    net::TcpStream,
    sync::{Arc, Mutex},
    thread,
};
use url::Url;

pub const CODE: &str = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";
pub const TOKEN: &str = "eyJhbGciOiJSUzI1NiJ9.eyJzdWIiOiJhbGljZSJ9.c2lnbmF0dXJl";
pub const LOOPBACK_OFF: &str = "this node does not sign the desktop app in; the loopback callback is off (access.allowLoopbackSignIn)";

/// What a fake node answers, apart from `/api/me` (always the fixture's account, `alice`).
#[derive(Clone)]
pub struct Node {
    pub handoff: Arc<dyn Fn() -> Vec<u8> + Send + Sync>,
    pub redeem: Arc<dyn Fn() -> Vec<u8> + Send + Sync>,
    pub me: String,
    /// The whole answer to `/api/me`, when it is not the fixture's.
    pub me_answer: Option<Vec<u8>>,
}

impl Node {
    pub fn signing_in(token: &str) -> Self {
        let body = format!("{{\"token\":\"{token}\"}}");
        Self {
            handoff: Arc::new(|| response(200, b"<p>continue</p>")),
            redeem: Arc::new(move || response(200, body.as_bytes())),
            me: ME.to_owned(),
            me_answer: None,
        }
    }

    pub fn start(&self) -> Server {
        let node = self.clone();
        Server::start(move |request| {
            let line = request.lines().next().unwrap_or_default();
            let target = line.split(' ').nth(1).unwrap_or_default();
            if line.starts_with("GET /app/handoff") {
                (node.handoff)()
            } else if line.starts_with("POST /app/redeem") {
                (node.redeem)()
            } else if target == "/api/me" {
                node.me_answer
                    .clone()
                    .unwrap_or_else(|| response(200, node.me.as_bytes()))
            } else {
                response(404, b"{}")
            }
        })
    }
}

/// The browser: it follows the handoff the way the node's page would, by coming back to the app's listener with a
/// code and the state the handoff carried. `opened` keeps every URL it was given.
pub struct FakeBrowser {
    pub opened: Mutex<Vec<String>>,
    pub comes_back: bool,
}

impl FakeBrowser {
    pub fn new(comes_back: bool) -> Self {
        Self {
            opened: Mutex::new(Vec::new()),
            comes_back,
        }
    }
}

impl Browser for FakeBrowser {
    fn open(&self, url: &Url) -> Result<(), SignInError> {
        self.opened.lock().unwrap().push(url.to_string());
        if !self.comes_back {
            return Ok(());
        }
        let query: HashMap<_, _> = url.query_pairs().into_owned().collect();
        let port: u16 = query["port"].parse().unwrap();
        let target = format!("/callback?code={CODE}&state={}", query["state"]);
        thread::spawn(move || {
            let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
            let request = format!("GET {target} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n");
            stream.write_all(request.as_bytes()).unwrap();
            let mut answer = String::new();
            let _ = stream.read_to_string(&mut answer);
        });
        Ok(())
    }
}

/// A store in memory. `fail` makes every call give that error; `calls` keeps what was asked.
#[derive(Default)]
pub struct MemoryStore {
    pub kept: Mutex<HashMap<TokenKey, String>>,
    pub fail: Option<StoreError>,
    pub calls: Mutex<Vec<&'static str>>,
}

impl MemoryStore {
    pub fn failing(error: StoreError) -> Self {
        Self {
            fail: Some(error),
            ..Self::default()
        }
    }

    fn call(&self, name: &'static str) -> Result<(), StoreError> {
        self.calls.lock().unwrap().push(name);
        self.fail.map_or(Ok(()), Err)
    }
}

impl TokenStore for MemoryStore {
    fn account_of(&self, origin: &NodeOrigin) -> Result<Option<String>, StoreError> {
        self.call("account_of")?;
        let kept = self.kept.lock().unwrap();
        Ok(kept
            .keys()
            .find(|key| key.origin() == origin.text())
            .map(|key| key.account().to_owned()))
    }

    fn check(&self) -> Result<(), StoreError> {
        self.call("check")
    }

    fn load(&self, key: &TokenKey) -> Result<Option<Token>, StoreError> {
        self.call("load")?;
        let kept = self.kept.lock().unwrap();
        Ok(kept.get(key).map(|text| Token::new(text).unwrap()))
    }

    fn save(&self, key: &TokenKey, token: &Token) -> Result<(), StoreError> {
        self.call("save")?;
        self.kept
            .lock()
            .unwrap()
            .insert(key.clone(), token.expose().to_owned());
        Ok(())
    }

    fn discard(&self, key: &TokenKey) -> Result<(), StoreError> {
        self.call("discard")?;
        self.kept.lock().unwrap().remove(key);
        Ok(())
    }
}
