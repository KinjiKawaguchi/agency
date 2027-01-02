# Changelog

## [0.5.0](https://github.com/KinjiKawaguchi/agency/compare/desktop-v0.4.0...desktop-v0.5.0) (2027-01-02)


### Features

* call a conversation チャット in Japanese ([#5647](https://github.com/KinjiKawaguchi/agency/issues/5647)) ([947b762](https://github.com/KinjiKawaguchi/agency/commit/947b7627085a2f02af7bc960fec5dc04ec10a61c))
* change a task's status and assignee by the owner's decision ([#5692](https://github.com/KinjiKawaguchi/agency/issues/5692)) ([8ae5776](https://github.com/KinjiKawaguchi/agency/commit/8ae577666327cae8a0abd11f614e2725049ef87f))
* **desktop:** keep an unanswered signed envelope across a restart ([#5509](https://github.com/KinjiKawaguchi/agency/issues/5509)) ([366eb58](https://github.com/KinjiKawaguchi/agency/commit/366eb585ee23b291b195348efca63c6209cba160))
* **desktop:** name the orgs the app still waits for ([#5853](https://github.com/KinjiKawaguchi/agency/issues/5853)) ([b005706](https://github.com/KinjiKawaguchi/agency/commit/b005706f71257b0834cf616e8448b58a6d2d46e9))
* **desktop:** read the decision log for queued and refused decisions ([#5491](https://github.com/KinjiKawaguchi/agency/issues/5491)) ([d500c4f](https://github.com/KinjiKawaguchi/agency/commit/d500c4fe19b86a8f7f25a8ba92a1d5c2d3bf4a5e))
* **desktop:** sign in both boxes with the app's key once added ([#5410](https://github.com/KinjiKawaguchi/agency/issues/5410)) ([fbba09e](https://github.com/KinjiKawaguchi/agency/commit/fbba09ec185b1edc454f249db98f3e231c4d030f))
* **desktop:** sign only on a machine whose qualification is recorded ([#5587](https://github.com/KinjiKawaguchi/agency/issues/5587)) ([c89af43](https://github.com/KinjiKawaguchi/agency/commit/c89af43d29b9d81622a19c2cbc2e38246abc2155))
* **desktop:** speak a message into the composer ([#5229](https://github.com/KinjiKawaguchi/agency/issues/5229)) ([8bd678d](https://github.com/KinjiKawaguchi/agency/commit/8bd678d77877f7dd3cb49a6a7ee612b1a44d245c))
* **node:** tell what kind of client a device is ([#6399](https://github.com/KinjiKawaguchi/agency/issues/6399)) ([8b38931](https://github.com/KinjiKawaguchi/agency/commit/8b38931a7a67b0bda7382e2890796d794da0feb7))


### Bug fixes

* **desktop:** offer the next step when a sending cannot go again ([#5823](https://github.com/KinjiKawaguchi/agency/issues/5823)) ([25581ef](https://github.com/KinjiKawaguchi/agency/commit/25581ef9169cc8543b51d38ecbc320e110a9e970))
* **desktop:** offer to add the app again when its key is lost ([#5576](https://github.com/KinjiKawaguchi/agency/issues/5576)) ([20cd2b3](https://github.com/KinjiKawaguchi/agency/commit/20cd2b31cebfcba0e56bc9693b3afd01fea563e8))
* **desktop:** offer to ask again once a request has ended ([#5820](https://github.com/KinjiKawaguchi/agency/issues/5820)) ([c5203b5](https://github.com/KinjiKawaguchi/agency/commit/c5203b50e4af93996d833ed51011e2e616cf034e))
* **desktop:** say what a request's page shows ([#5409](https://github.com/KinjiKawaguchi/agency/issues/5409)) ([7c35f3e](https://github.com/KinjiKawaguchi/agency/commit/7c35f3e51fe23b0a5d6c2d61cca8dd13ddae8c4d))
* **desktop:** say where to approve only for the orgs that are awaited ([#5935](https://github.com/KinjiKawaguchi/agency/issues/5935)) ([2315bab](https://github.com/KinjiKawaguchi/agency/commit/2315bab5b9c25d3dd2648b159f5de362241cd970))
* **desktop:** sign with the old key while a new one waits ([#5683](https://github.com/KinjiKawaguchi/agency/issues/5683)) ([c416502](https://github.com/KinjiKawaguchi/agency/commit/c41650285375ee97841b414c861d077d0ba3fdb6))
* **desktop:** take zbus 5.19.1, which reads past unknown header fields ([#5773](https://github.com/KinjiKawaguchi/agency/issues/5773)) ([0f7e655](https://github.com/KinjiKawaguchi/agency/commit/0f7e65518c91bdc249101a82066b1dd191ca158a))
* **desktop:** wait for the org that refused the device ([#5673](https://github.com/KinjiKawaguchi/agency/issues/5673)) ([7f04123](https://github.com/KinjiKawaguchi/agency/commit/7f04123a15a50a5d0235a2288fb29997646bf19e))
* **lint:** pass clippy 1.101 in both workspaces ([#5572](https://github.com/KinjiKawaguchi/agency/issues/5572)) ([5e2b129](https://github.com/KinjiKawaguchi/agency/commit/5e2b129597cede318469bec88aa02e010f6be202))
* **web:** make the list of chats the same as its sample ([#5914](https://github.com/KinjiKawaguchi/agency/issues/5914)) ([73d7a56](https://github.com/KinjiKawaguchi/agency/commit/73d7a56b8f5e4bb523e171a35c3ef5353b7c4474))


### Performance

* **web:** load request wording only where it is used ([#6041](https://github.com/KinjiKawaguchi/agency/issues/6041)) ([b4dd425](https://github.com/KinjiKawaguchi/agency/commit/b4dd425e8d485180522bf780b9fb949a14575628)), closes [#5863](https://github.com/KinjiKawaguchi/agency/issues/5863)


### Refactoring

* **web:** make the notices a feature ([#6357](https://github.com/KinjiKawaguchi/agency/issues/6357)) ([237ac32](https://github.com/KinjiKawaguchi/agency/commit/237ac328dcc29a911027d240a06d810ac04b1b04)), closes [#5605](https://github.com/KinjiKawaguchi/agency/issues/5605)


### Documentation

* say registering and ending a registration of a browser ([#5717](https://github.com/KinjiKawaguchi/agency/issues/5717)) ([2e21e33](https://github.com/KinjiKawaguchi/agency/commit/2e21e3306d95d6838d1e935d9437346864141317))
* **web:** describe the folders as they are, and mend old paths ([#6369](https://github.com/KinjiKawaguchi/agency/issues/6369)) ([96ee18b](https://github.com/KinjiKawaguchi/agency/commit/96ee18bf3803b4b4f0d1662b2e16e7f804d0cad0))

## [0.4.0](https://github.com/KinjiKawaguchi/agency/compare/desktop-v0.3.1...desktop-v0.4.0) (2026-12-18)


### Features

* **desktop:** decide which agents' replies the app tells of ([#4722](https://github.com/KinjiKawaguchi/agency/issues/4722)) ([4e47ed2](https://github.com/KinjiKawaguchi/agency/commit/4e47ed20cb50b0a3956bafa8c112f08df5e2c16a))
* **desktop:** notify the person of an agent's reply ([#4730](https://github.com/KinjiKawaguchi/agency/issues/4730)) ([5d5755d](https://github.com/KinjiKawaguchi/agency/commit/5d5755dffcc0ebc552703d8a34a4a5945ad41ced))
* **desktop:** start the pairing page's key at its first press ([#4479](https://github.com/KinjiKawaguchi/agency/issues/4479)) ([923c5fc](https://github.com/KinjiKawaguchi/agency/commit/923c5fc47597571529b7fe78d2a185d54ca7c061))
* **node:** the owner's device approves a held root change ([#4749](https://github.com/KinjiKawaguchi/agency/issues/4749)) ([dfa68da](https://github.com/KinjiKawaguchi/agency/commit/dfa68da913f81ef51b5808c379ce6f98aa4ac12a))
* **proto:** agents' settings and team practices in the org definition ([#4732](https://github.com/KinjiKawaguchi/agency/issues/4732)) ([7299643](https://github.com/KinjiKawaguchi/agency/commit/7299643dca60333b258156bd734e93892562d0d1))


### Bug fixes

* **inbox:** send a comment and a thread reply from the keyboard ([#4695](https://github.com/KinjiKawaguchi/agency/issues/4695)) ([896ad4e](https://github.com/KinjiKawaguchi/agency/commit/896ad4e217c7eaee7a0e84778de5a7509b5335ec))

## [0.3.1](https://github.com/KinjiKawaguchi/agency/compare/desktop-v0.3.0...desktop-v0.3.1) (2026-12-14)


### Bug fixes

* **desktop:** keep a key the book names when its start swap fails ([#4424](https://github.com/KinjiKawaguchi/agency/issues/4424)) ([5242006](https://github.com/KinjiKawaguchi/agency/commit/524200623953c9a490f343a5362fc41aa3746a58))

## [0.3.0](https://github.com/KinjiKawaguchi/agency/compare/desktop-v0.2.0...desktop-v0.3.0) (2026-12-13)


### Features

* **desktop:** forget a retired key on the same run as a pending one ([#4261](https://github.com/KinjiKawaguchi/agency/issues/4261)) ([0b3bf6d](https://github.com/KinjiKawaguchi/agency/commit/0b3bf6deb659f941969c8a6781d8f0b0b5d4b0a3))
* **desktop:** open the pair's key for the page, or make it, named by a swap on the book that was read ([#4250](https://github.com/KinjiKawaguchi/agency/issues/4250)) ([8db393c](https://github.com/KinjiKawaguchi/agency/commit/8db393c5385df6b4d91cd132c2c37553d1eebaaf))
* **desktop:** say why the app's key was not started for the page ([#4306](https://github.com/KinjiKawaguchi/agency/issues/4306)) ([8476bfb](https://github.com/KinjiKawaguchi/agency/commit/8476bfbe7dfa1740c93c190f9e5ca9b2ea8f84dd))


### Bug fixes

* **desktop:** keep a new key whose book was written when the flush after it fails ([#4420](https://github.com/KinjiKawaguchi/agency/issues/4420)) ([3f7879d](https://github.com/KinjiKawaguchi/agency/commit/3f7879df0f9e9858337d1fc147155f002c82cc05))

## [0.2.0](https://github.com/KinjiKawaguchi/agency/compare/desktop-v0.1.0...desktop-v0.2.0) (2026-12-12)


### Features

* **clients:** a chosen option can be cleared before deciding ([#4102](https://github.com/KinjiKawaguchi/agency/issues/4102)) ([5bc9bfa](https://github.com/KinjiKawaguchi/agency/commit/5bc9bfa5f68b5115940c95099c9681b4b3c452b3))
* **desktop:** a raw key is no Provider; qualify checks the store ([#3976](https://github.com/KinjiKawaguchi/agency/issues/3976)) ([bbb3d5d](https://github.com/KinjiKawaguchi/agency/commit/bbb3d5de6572c06a2fa701664d496305dfb9ed25))
* **desktop:** a talk message is signed by the device key of its own sign-in ([#4010](https://github.com/KinjiKawaguchi/agency/issues/4010)) ([4886765](https://github.com/KinjiKawaguchi/agency/commit/488676581bbc7a2371ef469ff2f1f3660ea44e46))
* **desktop:** forget a pending key only for a pair nothing holds ([#4223](https://github.com/KinjiKawaguchi/agency/issues/4223)) ([1107d63](https://github.com/KinjiKawaguchi/agency/commit/1107d63ce20365417ce67ee42bf4b60a0b882ce3))
* **desktop:** forget a pending key only on the node's evidence ([#4139](https://github.com/KinjiKawaguchi/agency/issues/4139)) ([e5f79a2](https://github.com/KinjiKawaguchi/agency/commit/e5f79a26d8b442779bd1b1193347b660a4ad70ab))
* **desktop:** keep the key book in a compare-and-swap file store ([#4146](https://github.com/KinjiKawaguchi/agency/issues/4146)) ([a6454ff](https://github.com/KinjiKawaguchi/agency/commit/a6454ff4a81667294ea61e1ad26931819ce26e42))
* **desktop:** open the kept device key first and never replace it ([#3967](https://github.com/KinjiKawaguchi/agency/issues/3967)) ([6827915](https://github.com/KinjiKawaguchi/agency/commit/682791560b02970b57b8daed3b73f7720dfce15d))
* **desktop:** pairing is added only when the node lists the key ([#3985](https://github.com/KinjiKawaguchi/agency/issues/3985)) ([302c26e](https://github.com/KinjiKawaguchi/agency/commit/302c26e4b1927c796fd7d908f472c6f6df03b8dc))
* **desktop:** read the account's devices and post a request to add one ([#3983](https://github.com/KinjiKawaguchi/agency/issues/3983)) ([2e6b367](https://github.com/KinjiKawaguchi/agency/commit/2e6b3673bce137cc6ef7371164b7c17fada7061a))
* **desktop:** replace a key the node removed, forget the old one ([#4143](https://github.com/KinjiKawaguchi/agency/issues/4143)) ([0cb6956](https://github.com/KinjiKawaguchi/agency/commit/0cb6956900f362963f03c3e5d5d72bb8c5b9593e))
* **desktop:** the frame shows the page that adds the app ([#4132](https://github.com/KinjiKawaguchi/agency/issues/4132)) ([588c7fe](https://github.com/KinjiKawaguchi/agency/commit/588c7fe9778417d5f6340741f51e52014b4e41e4))
* **desktop:** the home node over the Client API for pairing ([#3997](https://github.com/KinjiKawaguchi/agency/issues/3997)) ([8253fee](https://github.com/KinjiKawaguchi/agency/commit/8253fee03c23e11871a0a60b17237e8fea15f064))
* **desktop:** the key moves into the signing state once added ([#4140](https://github.com/KinjiKawaguchi/agency/issues/4140)) ([feffe6e](https://github.com/KinjiKawaguchi/agency/commit/feffe6e91c76b8fae6672e462513f511e5291454))
* **desktop:** the notices that offer the page to add this app ([#4125](https://github.com/KinjiKawaguchi/agency/issues/4125)) ([8b6c31c](https://github.com/KinjiKawaguchi/agency/commit/8b6c31c1f3ba67e6aa8ba46217f9f15805a0de89))
* **desktop:** the page makes the new key through its backend ([#4189](https://github.com/KinjiKawaguchi/agency/issues/4189)) ([dcbdd64](https://github.com/KinjiKawaguchi/agency/commit/dcbdd645f5eb3e47abf1949290b431880cc0e069))
* **desktop:** the page offers a new key after the node removed the old ([#4145](https://github.com/KinjiKawaguchi/agency/issues/4145)) ([998556e](https://github.com/KinjiKawaguchi/agency/commit/998556ea06de68a36e4734bd4d068a09f2927f1d))
* **desktop:** the page says how the request gets approved ([#4133](https://github.com/KinjiKawaguchi/agency/issues/4133)) ([1490d7f](https://github.com/KinjiKawaguchi/agency/commit/1490d7fd43b7bdd31fc9b99d33db8841d6ab891e))
* **desktop:** the page where this app asks to be added ([#4119](https://github.com/KinjiKawaguchi/agency/issues/4119)) ([f5d7368](https://github.com/KinjiKawaguchi/agency/commit/f5d73687137d2355e8d4bd680e3cee196e05c7f9))
* **desktop:** the pairing node takes its pair from the token it was kept for ([#4004](https://github.com/KinjiKawaguchi/agency/issues/4004)) ([c0f00b0](https://github.com/KinjiKawaguchi/agency/commit/c0f00b0c82dd25a662b6e25d038686b07cb1cf1b))
* **desktop:** the state of the add-this-app screen and its first name ([#4106](https://github.com/KinjiKawaguchi/agency/issues/4106)) ([4781e34](https://github.com/KinjiKawaguchi/agency/commit/4781e34910fb132ed35f7d9899a726165a708dfd))
* **desktop:** the Windows key store, and one maker of the fact ([#3974](https://github.com/KinjiKawaguchi/agency/issues/3974)) ([2bb69d2](https://github.com/KinjiKawaguchi/agency/commit/2bb69d294c09b23b29d2c6ca0b64949fd81a1a44))
* **desktop:** the words of how this app gets approved ([#4122](https://github.com/KinjiKawaguchi/agency/issues/4122)) ([f886e7d](https://github.com/KinjiKawaguchi/agency/commit/f886e7d9e07389591d1af5f74cd949a04a96f395))
* **desktop:** the words of the screen where this app asks to be added ([#4087](https://github.com/KinjiKawaguchi/agency/issues/4087)) ([aa94b1d](https://github.com/KinjiKawaguchi/agency/commit/aa94b1d677dfdc4da18458022df29d1f4ae8695b))
* **desktop:** where to approve, read from the node's list ([#4120](https://github.com/KinjiKawaguchi/agency/issues/4120)) ([f161617](https://github.com/KinjiKawaguchi/agency/commit/f161617cf19ad8e1a70178d626d6dee9ee46d0f5))
* **talk:** a sent message stays on screen from the moment it is sent ([#4138](https://github.com/KinjiKawaguchi/agency/issues/4138)) ([2219c6a](https://github.com/KinjiKawaguchi/agency/commit/2219c6a0e98808b7da5c9566272fe7581cb39243))


### Bug fixes

* **desktop:** read the adapter's source with either line ending ([#3978](https://github.com/KinjiKawaguchi/agency/issues/3978)) ([df45d9b](https://github.com/KinjiKawaguchi/agency/commit/df45d9b07228324d080b701d1cc8c4ce04bfb41a))
* **desktop:** the installer check's stand-in app refuses the signer flag ([#3990](https://github.com/KinjiKawaguchi/agency/issues/3990)) ([0e3cb5b](https://github.com/KinjiKawaguchi/agency/commit/0e3cb5bb8b7664187c42ff44d326a00a6c9af138))


### Refactoring

* **desktop:** remove the disposable inbox prototype ([#4095](https://github.com/KinjiKawaguchi/agency/issues/4095)) ([56aa993](https://github.com/KinjiKawaguchi/agency/commit/56aa9932e767320a7f6914713b08177929574d24))
* **desktop:** the signer's pair comes from the sending client ([#4103](https://github.com/KinjiKawaguchi/agency/issues/4103)) ([271bd95](https://github.com/KinjiKawaguchi/agency/commit/271bd951dfee53cf133107ee7f7261379cb80c07))

## 0.1.0 (2026-12-09)


### Features

* **desktop:** a decide box per opened request, kept through reads ([#3356](https://github.com/KinjiKawaguchi/agency/issues/3356)) ([1bb6e58](https://github.com/KinjiKawaguchi/agency/commit/1bb6e583f37a803c3af47a81f3bceb11a6c29f04))
* **desktop:** a qualification run that leaves a public record ([#3772](https://github.com/KinjiKawaguchi/agency/issues/3772)) ([2e48639](https://github.com/KinjiKawaguchi/agency/commit/2e486398939f09cb27b16af9098dd15c62598892))
* **desktop:** a throwaway signing key for the capture build ([#3443](https://github.com/KinjiKawaguchi/agency/issues/3443)) ([1b389a5](https://github.com/KinjiKawaguchi/agency/commit/1b389a5a29fa2f8e1a10e6c3686bd959705a6562))
* **desktop:** an app frame with a rail that leads to talk ([#3636](https://github.com/KinjiKawaguchi/agency/issues/3636)) ([2fbb56a](https://github.com/KinjiKawaguchi/agency/commit/2fbb56a7488ffffac54d21ea047028c4f104ef9a))
* **desktop:** find a node's last signed-in account in the store ([#3275](https://github.com/KinjiKawaguchi/agency/issues/3275)) ([d34bb89](https://github.com/KinjiKawaguchi/agency/commit/d34bb89a1ad281ec40216b076ad4a2ae7517f11f))
* **desktop:** keep the sign-in token in the platform's credential store ([#3253](https://github.com/KinjiKawaguchi/agency/issues/3253)) ([d625313](https://github.com/KinjiKawaguchi/agency/commit/d6253133e75338eac5cfc3cf6ae79f7065b8ae00))
* **desktop:** keep the talk state: access, list filters, read mark, custody note ([#3604](https://github.com/KinjiKawaguchi/agency/issues/3604)) ([5115f53](https://github.com/KinjiKawaguchi/agency/commit/5115f53b98d933917d39dde36fe9936a1e2aebe9))
* **desktop:** let the person cancel a sign-in that waits for the browser ([#3300](https://github.com/KinjiKawaguchi/agency/issues/3300)) ([4b5463a](https://github.com/KinjiKawaguchi/agency/commit/4b5463ad0f49ee8c2be92abd95365e5899a71fab))
* **desktop:** let the person stop the confirmation and bring it back ([#3486](https://github.com/KinjiKawaguchi/agency/issues/3486)) ([bcadc96](https://github.com/KinjiKawaguchi/agency/commit/bcadc96b21973df129069fd2c1b337ee3ecbd0d8))
* **desktop:** open a conversation from the talk list and read it ([#3691](https://github.com/KinjiKawaguchi/agency/issues/3691)) ([dee39a1](https://github.com/KinjiKawaguchi/agency/commit/dee39a186afe5842ddf3eb35127990d6dfe14429))
* **desktop:** post a message and a read mark, telling answers apart ([#3710](https://github.com/KinjiKawaguchi/agency/issues/3710)) ([1c28afa](https://github.com/KinjiKawaguchi/agency/commit/1c28afaeca4c73e8e300cc57226ac2c8978e19af))
* **desktop:** qualify a device key and scope its reference ([#3551](https://github.com/KinjiKawaguchi/agency/issues/3551)) ([049e4a8](https://github.com/KinjiKawaguchi/agency/commit/049e4a8b066cc68e33b855ce47c7bcf95edb1ade))
* **desktop:** read the talk list and a conversation ([#3600](https://github.com/KinjiKawaguchi/agency/issues/3600)) ([05a99a4](https://github.com/KinjiKawaguchi/agency/commit/05a99a49ed7ae36cca54596805c1b830fcbe46b8))
* **desktop:** redeem the sign-in code and keep its token ([#3241](https://github.com/KinjiKawaguchi/agency/issues/3241)) ([f6e4fd8](https://github.com/KinjiKawaguchi/agency/commit/f6e4fd8da577865751eaa57f2b43cb1f10217a0f))
* **desktop:** say why there is no box where no key can sign ([#3367](https://github.com/KinjiKawaguchi/agency/issues/3367)) ([7bba821](https://github.com/KinjiKawaguchi/agency/commit/7bba821b39b0c4a6ee0faa0576ffc860cff6985c))
* **desktop:** sign in from the app and read the inbox with the token ([#3311](https://github.com/KinjiKawaguchi/agency/issues/3311)) ([d1edba8](https://github.com/KinjiKawaguchi/agency/commit/d1edba81f7d18d758dcfc339eb397f18f9235b29))
* **desktop:** the bar that keeps deciding in reach, and its sheet ([#3416](https://github.com/KinjiKawaguchi/agency/issues/3416)) ([3b0b390](https://github.com/KinjiKawaguchi/agency/commit/3b0b3907e758dbed7f10152c1942d82219995001))
* **desktop:** the box's last two words from the web, and every web file readable ([#3373](https://github.com/KinjiKawaguchi/agency/issues/3373)) ([deb5136](https://github.com/KinjiKawaguchi/agency/commit/deb51366ff1f3ff6ce210e62845872f9c2b1e359))
* **desktop:** the composer's words, the web's and the app's own ([#3712](https://github.com/KinjiKawaguchi/agency/issues/3712)) ([a0f7923](https://github.com/KinjiKawaguchi/agency/commit/a0f7923646d9ef8fbd2ea32d4cc7c7d6ba1a53a5))
* **desktop:** the decide box, with its options, note and keys ([#3385](https://github.com/KinjiKawaguchi/agency/issues/3385)) ([87acc69](https://github.com/KinjiKawaguchi/agency/commit/87acc693df435cbfc4fec83477bdfef32d560730))
* **desktop:** the decide box's words, the web's and the app's own ([#3346](https://github.com/KinjiKawaguchi/agency/issues/3346)) ([7d7d9e1](https://github.com/KinjiKawaguchi/agency/commit/7d7d9e1e5955cb7ee66c79ca6e196f39c85dbfdc))
* **desktop:** the decide confirmation and the 1400px column ([#3421](https://github.com/KinjiKawaguchi/agency/issues/3421)) ([0381b91](https://github.com/KinjiKawaguchi/agency/commit/0381b91712092e4c655a24726217de3170baf0a1))
* **desktop:** the model of a conversation's thread, its message lines and refusals ([#3680](https://github.com/KinjiKawaguchi/agency/issues/3680)) ([61e5ac2](https://github.com/KinjiKawaguchi/agency/commit/61e5ac267402bd521d217b8e657029e6a0c9c1e8))
* **desktop:** the send takes the client's answers, ages its signature ([#3727](https://github.com/KinjiKawaguchi/agency/issues/3727)) ([f5bd095](https://github.com/KinjiKawaguchi/agency/commit/f5bd095265606bb9c904dd2ff46ca99a37c4972e))
* **desktop:** the signed message to an agent, made and completed once ([#3704](https://github.com/KinjiKawaguchi/agency/issues/3704)) ([55d2d55](https://github.com/KinjiKawaguchi/agency/commit/55d2d558fdeac5a05504aa57cf9468645dfd5c97))
* **desktop:** the talk list, with the agents the account may talk to ([#3663](https://github.com/KinjiKawaguchi/agency/issues/3663)) ([3ce3f40](https://github.com/KinjiKawaguchi/agency/commit/3ce3f407b72b6e3bc0056ec0fa1d8b92a1c91dea))
* **desktop:** the talk words, generated from the web's ([#3612](https://github.com/KinjiKawaguchi/agency/issues/3612)) ([b6ba1b6](https://github.com/KinjiKawaguchi/agency/commit/b6ba1b681dd19c80301e9b507f9cdda7a50df6ed))
* **desktop:** the text of a message and one send as plain functions ([#3698](https://github.com/KinjiKawaguchi/agency/issues/3698)) ([4b0f130](https://github.com/KinjiKawaguchi/agency/commit/4b0f130feb7c3504581dd145521e22c840a881cd))
* **desktop:** the Windows key provider, for the qualification run ([#3791](https://github.com/KinjiKawaguchi/agency/issues/3791)) ([ff81378](https://github.com/KinjiKawaguchi/agency/commit/ff813784a54bc6f6dae5eaf172e95c8ad66b736b))
* **desktop:** title a rename that waits for the root key ([#3424](https://github.com/KinjiKawaguchi/agency/issues/3424)) ([5f4dcda](https://github.com/KinjiKawaguchi/agency/commit/5f4dcdad44f260e3fdcb95f897ea217ba2a58e73))
* **desktop:** word the sign-in screen's states and map errors to them ([#3260](https://github.com/KinjiKawaguchi/agency/issues/3260)) ([2b0d6a1](https://github.com/KinjiKawaguchi/agency/commit/2b0d6a1cf5dbad7a11b9ce5ea3da7f206d05a0ef))
* **desktop:** write to an agent under its conversation ([#3739](https://github.com/KinjiKawaguchi/agency/issues/3739)) ([ee8a52e](https://github.com/KinjiKawaguchi/agency/commit/ee8a52e9d87ea84b646a94553c4ddde010df044b))


### Bug fixes

* **ci:** run each desktop mutant from its own target, in more legs ([#3420](https://github.com/KinjiKawaguchi/agency/issues/3420)) ([4ed172c](https://github.com/KinjiKawaguchi/agency/commit/4ed172c3d5cc3c517b67be4b0fd5fe4ec66b3fef))
* **desktop:** a read mark that failed is not sent at every start ([#3627](https://github.com/KinjiKawaguchi/agency/issues/3627)) ([2559cc1](https://github.com/KinjiKawaguchi/agency/commit/2559cc1c6a3cbe0ae0e923deac75d0a7ace47fc2))
* **desktop:** let the settings note take the width beside its switch ([#3528](https://github.com/KinjiKawaguchi/agency/issues/3528)) ([9008444](https://github.com/KinjiKawaguchi/agency/commit/9008444b42937201107ef99a4b0e68907dae6735))
* **desktop:** wrap Japanese text by the line rules ([#3361](https://github.com/KinjiKawaguchi/agency/issues/3361)) ([3bdf755](https://github.com/KinjiKawaguchi/agency/commit/3bdf75591a4f127032a9fe8ad45094caee489fc5))
* **web:** the off note says a changed explanation is confirmed anyway ([#3511](https://github.com/KinjiKawaguchi/agency/issues/3511)) ([9709dc7](https://github.com/KinjiKawaguchi/agency/commit/9709dc73c175166b7f4abdf5ee44afd22c1664ed))


### Documentation

* name the files of the jobs that comments place in ci.yml ([#3290](https://github.com/KinjiKawaguchi/agency/issues/3290)) ([016f4a2](https://github.com/KinjiKawaguchi/agency/commit/016f4a227b4f1d321d7a0d1f94d8edbd2d42d019))
