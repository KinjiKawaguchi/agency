# Changelog

## 0.1.0 (2026-12-06)


### Features

* **desktop:** add the deciding model with a recording fake provider ([#2202](https://github.com/KinjiKawaguchi/agency/issues/2202)) ([9e88329](https://github.com/KinjiKawaguchi/agency/commit/9e883296b700351cf49764a8619470bec8acd688))
* **desktop:** draw a request's explanation as the web does ([#2621](https://github.com/KinjiKawaguchi/agency/issues/2621)) ([d39d9da](https://github.com/KinjiKawaguchi/agency/commit/d39d9da69d300f54795bf234dfadaeacccc98c09))
* **desktop:** draw the production inbox list for a development node ([#1876](https://github.com/KinjiKawaguchi/agency/issues/1876)) ([79969e7](https://github.com/KinjiKawaguchi/agency/commit/79969e70e2226dfd8aa1c653dd9329ed1b63726f))
* **desktop:** give the desktop the web's root change words ([#1816](https://github.com/KinjiKawaguchi/agency/issues/1816)) ([2f5cc50](https://github.com/KinjiKawaguchi/agency/commit/2f5cc507c8aa6323a544dbd843b7b85ed6de2558))
* **desktop:** move through the inbox with j and k ([#2135](https://github.com/KinjiKawaguchi/agency/issues/2135)) ([e15ede1](https://github.com/KinjiKawaguchi/agency/commit/e15ede19e10d22193f5678606ee10b87116d16b9))
* **desktop:** open a request read-only from the inbox list ([#1929](https://github.com/KinjiKawaguchi/agency/issues/1929)) ([5d4a12b](https://github.com/KinjiKawaguchi/agency/commit/5d4a12bcb8e4084a29f2053595fb34c4ac8d44bc))
* **desktop:** read a request's explanation as the web's model does ([#2261](https://github.com/KinjiKawaguchi/agency/issues/2261)) ([289b7c8](https://github.com/KinjiKawaguchi/agency/commit/289b7c8c38cd64024e0b688751149cdf3628a9d7))
* **desktop:** read the home node with the sign-in's token ([#2146](https://github.com/KinjiKawaguchi/agency/issues/2146)) ([b266b33](https://github.com/KinjiKawaguchi/agency/commit/b266b33b2150ef8d4204693ddd9623ceb531cc1f))
* **desktop:** say an unreadable time with the web's word ([#2047](https://github.com/KinjiKawaguchi/agency/issues/2047)) ([fdb16c6](https://github.com/KinjiKawaguchi/agency/commit/fdb16c6cc35ac122c41e57c5fbd224eca6b33aad))
* **desktop:** show the teams read when another team's read fails ([#2130](https://github.com/KinjiKawaguchi/agency/issues/2130)) ([97531d1](https://github.com/KinjiKawaguchi/agency/commit/97531d15270186d06d9222bcb135c66dde39b2b5))
* **desktop:** start the sign-in with a loopback callback listener ([#2144](https://github.com/KinjiKawaguchi/agency/issues/2144)) ([e2584ed](https://github.com/KinjiKawaguchi/agency/commit/e2584ed87e3ab5991536266140b71da086de805e))
* **desktop:** tell each inbox read state and failed read ([#1811](https://github.com/KinjiKawaguchi/agency/issues/1811)) ([4e47b2b](https://github.com/KinjiKawaguchi/agency/commit/4e47b2b1704d4b26437c00e793452aecb3429d21))


### Bug fixes

* **ci:** give the desktop mutants' build a cache of its own ([#2611](https://github.com/KinjiKawaguchi/agency/issues/2611)) ([b28cd5e](https://github.com/KinjiKawaguchi/agency/commit/b28cd5ecbfc92b68f5c0df5cd01a05d7555d0143))
* **ci:** no shell script pipes into a reader that stops early ([#2594](https://github.com/KinjiKawaguchi/agency/issues/2594)) ([88afadf](https://github.com/KinjiKawaguchi/agency/commit/88afadff94be4e13d17155eb78632738d453bdfa))
* **deps:** update rust crate base64 to 0.23 ([#2712](https://github.com/KinjiKawaguchi/agency/issues/2712)) ([2ca63a0](https://github.com/KinjiKawaguchi/agency/commit/2ca63a09996e750c01019a5d0f9fe2b67cd60ac5))
* **deps:** update rust crate getrandom to 0.4 ([#2713](https://github.com/KinjiKawaguchi/agency/issues/2713)) ([fbf99af](https://github.com/KinjiKawaguchi/agency/commit/fbf99af83e08a485de5c03ab172a4b289100cefa))
* **deps:** update rust crate libc to v0.2.189 ([#2596](https://github.com/KinjiKawaguchi/agency/issues/2596)) ([eb9308f](https://github.com/KinjiKawaguchi/agency/commit/eb9308f005671897a93333f96918cf5a5b83654f))
* **deps:** update rust crate reqwest to 0.13 ([#2754](https://github.com/KinjiKawaguchi/agency/issues/2754)) ([f2cc166](https://github.com/KinjiKawaguchi/agency/commit/f2cc166fdc72066ec483d75403c3c20ce4a7a531))
* **deps:** update rust crate sha2 to v0.11.3 ([#2756](https://github.com/KinjiKawaguchi/agency/issues/2756)) ([d9bad73](https://github.com/KinjiKawaguchi/agency/commit/d9bad738a67409f71c7bd9c4f6de48ed8526b197))
* **desktop:** give each row, place and author its own element id ([#1994](https://github.com/KinjiKawaguchi/agency/issues/1994)) ([b1d8eb0](https://github.com/KinjiKawaguchi/agency/commit/b1d8eb04a17192c92017d4a90713ee64ab4cbccd))
* **desktop:** no headings while loading, the web's refused words, no count line ([#2049](https://github.com/KinjiKawaguchi/agency/issues/2049)) ([9ec2d68](https://github.com/KinjiKawaguchi/agency/commit/9ec2d68dae59e9455cd46b34b00c1dafdca12a87))
* **desktop:** read the whole name before the signature check decides ([#2580](https://github.com/KinjiKawaguchi/agency/issues/2580)) ([9f4b79e](https://github.com/KinjiKawaguchi/agency/commit/9f4b79e4723c8154264f20a90d91b788c5de71e0))
* **desktop:** say how to open a request only beside rows to open ([#1997](https://github.com/KinjiKawaguchi/agency/issues/1997)) ([7349bd0](https://github.com/KinjiKawaguchi/agency/commit/7349bd06770574bb84c00671f7182fc45b59ecfc))
* **desktop:** size capture windows only after their first frame ([#1968](https://github.com/KinjiKawaguchi/agency/issues/1968)) ([5c09269](https://github.com/KinjiKawaguchi/agency/commit/5c09269a2f8022f083ec1aabfd330d4bb3d03d9c))
