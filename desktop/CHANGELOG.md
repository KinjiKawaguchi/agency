# Changelog

## 0.1.0 (2026-12-05)


### Features

* **desktop:** check the inbox words against the web's wording ([#1410](https://github.com/KinjiKawaguchi/agency/issues/1410)) ([ffaeca7](https://github.com/KinjiKawaguchi/agency/commit/ffaeca734a81a0dc603f341b1427866f64869d3c))
* **desktop:** draw the production inbox list for a development node ([#1876](https://github.com/KinjiKawaguchi/agency/issues/1876)) ([79969e7](https://github.com/KinjiKawaguchi/agency/commit/79969e70e2226dfd8aa1c653dd9329ed1b63726f))
* **desktop:** give the desktop the web's root change words ([#1816](https://github.com/KinjiKawaguchi/agency/issues/1816)) ([2f5cc50](https://github.com/KinjiKawaguchi/agency/commit/2f5cc507c8aa6323a544dbd843b7b85ed6de2558))
* **desktop:** keep inbox state scoped across reads and replies ([#1566](https://github.com/KinjiKawaguchi/agency/issues/1566)) ([80a0a58](https://github.com/KinjiKawaguchi/agency/commit/80a0a5829defee6ecb432391a85820af23e7410b))
* **desktop:** move through the inbox with j and k ([#2135](https://github.com/KinjiKawaguchi/agency/issues/2135)) ([e15ede1](https://github.com/KinjiKawaguchi/agency/commit/e15ede19e10d22193f5678606ee10b87116d16b9))
* **desktop:** open a request read-only from the inbox list ([#1929](https://github.com/KinjiKawaguchi/agency/issues/1929)) ([5d4a12b](https://github.com/KinjiKawaguchi/agency/commit/5d4a12bcb8e4084a29f2053595fb34c4ac8d44bc))
* **desktop:** open the app's window and start-test it with --smoke ([#1435](https://github.com/KinjiKawaguchi/agency/issues/1435)) ([5ea8726](https://github.com/KinjiKawaguchi/agency/commit/5ea8726af14f7df0eae434f3be77c445c7bb2b9d))
* **desktop:** prepare inbox reads and startup app checks ([#1370](https://github.com/KinjiKawaguchi/agency/issues/1370)) ([b4c9632](https://github.com/KinjiKawaguchi/agency/commit/b4c96321355d0c3d8245a848bc3f24459bad609e))
* **desktop:** prototype the inbox on released GPUI ([#1262](https://github.com/KinjiKawaguchi/agency/issues/1262)) ([b2780a1](https://github.com/KinjiKawaguchi/agency/commit/b2780a1cb29bd04052d3c90fb3913b15ec502311))
* **desktop:** read the home node with the sign-in's token ([#2146](https://github.com/KinjiKawaguchi/agency/issues/2146)) ([b266b33](https://github.com/KinjiKawaguchi/agency/commit/b266b33b2150ef8d4204693ddd9623ceb531cc1f))
* **desktop:** say an unreadable time with the web's word ([#2047](https://github.com/KinjiKawaguchi/agency/issues/2047)) ([fdb16c6](https://github.com/KinjiKawaguchi/agency/commit/fdb16c6cc35ac122c41e57c5fbd224eca6b33aad))
* **desktop:** show startup compatibility before account reads ([#1631](https://github.com/KinjiKawaguchi/agency/issues/1631)) ([3d2043c](https://github.com/KinjiKawaguchi/agency/commit/3d2043c6619fae2894aa1625105edc192a506203))
* **desktop:** show the teams read when another team's read fails ([#2130](https://github.com/KinjiKawaguchi/agency/issues/2130)) ([97531d1](https://github.com/KinjiKawaguchi/agency/commit/97531d15270186d06d9222bcb135c66dde39b2b5))
* **desktop:** start the sign-in with a loopback callback listener ([#2144](https://github.com/KinjiKawaguchi/agency/issues/2144)) ([e2584ed](https://github.com/KinjiKawaguchi/agency/commit/e2584ed87e3ab5991536266140b71da086de805e))
* **desktop:** tell each inbox read state and failed read ([#1811](https://github.com/KinjiKawaguchi/agency/issues/1811)) ([4e47b2b](https://github.com/KinjiKawaguchi/agency/commit/4e47b2b1704d4b26437c00e793452aecb3429d21))


### Bug fixes

* **desktop:** give each row, place and author its own element id ([#1994](https://github.com/KinjiKawaguchi/agency/issues/1994)) ([b1d8eb0](https://github.com/KinjiKawaguchi/agency/commit/b1d8eb04a17192c92017d4a90713ee64ab4cbccd))
* **desktop:** no headings while loading, the web's refused words, no count line ([#2049](https://github.com/KinjiKawaguchi/agency/issues/2049)) ([9ec2d68](https://github.com/KinjiKawaguchi/agency/commit/9ec2d68dae59e9455cd46b34b00c1dafdca12a87))
* **desktop:** read late requests in the client test server on Windows ([#1426](https://github.com/KinjiKawaguchi/agency/issues/1426)) ([786415a](https://github.com/KinjiKawaguchi/agency/commit/786415a754e40c3f451c5dcbe1257a08581ee266))
* **desktop:** say how to open a request only beside rows to open ([#1997](https://github.com/KinjiKawaguchi/agency/issues/1997)) ([7349bd0](https://github.com/KinjiKawaguchi/agency/commit/7349bd06770574bb84c00671f7182fc45b59ecfc))
* **desktop:** size capture windows only after their first frame ([#1968](https://github.com/KinjiKawaguchi/agency/issues/1968)) ([5c09269](https://github.com/KinjiKawaguchi/agency/commit/5c09269a2f8022f083ec1aabfd330d4bb3d03d9c))
* **web:** tell where the list is on the empty detail pane ([#1612](https://github.com/KinjiKawaguchi/agency/issues/1612)) ([93ca888](https://github.com/KinjiKawaguchi/agency/commit/93ca888a1201d3b7960fcba57f819bb56199dabd))


### Refactoring

* **desktop:** share read messages without app state ([#1616](https://github.com/KinjiKawaguchi/agency/issues/1616)) ([7a00ae7](https://github.com/KinjiKawaguchi/agency/commit/7a00ae71d3cf95031a5bbff6ff90f2bcc1e85219))
* **desktop:** share the search and filter layout ([#1637](https://github.com/KinjiKawaguchi/agency/issues/1637)) ([e72e3a1](https://github.com/KinjiKawaguchi/agency/commit/e72e3a1ec3c09f61caca15412f8b0bd3e7169119))


### Documentation

* **desktop:** define hardware custody and presence boundaries ([#1351](https://github.com/KinjiKawaguchi/agency/issues/1351)) ([ee7b289](https://github.com/KinjiKawaguchi/agency/commit/ee7b2897946799a6796de8b6f95fcb9b6eedd57c))
