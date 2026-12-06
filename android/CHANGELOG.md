# Changelog

## [0.1.0](https://github.com/KinjiKawaguchi/agency/compare/android-v0.0.1...android-v0.1.0) (2026-12-06)


### ⚠ BREAKING CHANGES

* **proto:** a node refuses a P-256 signature with the high s. The iPhone and Mac apps before 0.4.0 and the Android app before its release with agency#1458 sign with it about half the time; set oldestApp to those releases when upgrading.

### Features

* **android:** a reading type that cannot be shown as none ([#2104](https://github.com/KinjiKawaguchi/agency/issues/2104)) ([2fd46ed](https://github.com/KinjiKawaguchi/agency/commit/2fd46edd9c46a3de9cd7ff1120e156972c6ac751))
* **android:** keep organization reads within admitted sessions ([#2244](https://github.com/KinjiKawaguchi/agency/issues/2244)) ([a7d093f](https://github.com/KinjiKawaguchi/agency/commit/a7d093feb0a3b1ce16221d1d4cdee6cf11dea5e2))
* **android:** link URLs in explanations ([#2312](https://github.com/KinjiKawaguchi/agency/issues/2312)) ([42f0394](https://github.com/KinjiKawaguchi/agency/commit/42f0394640e7c06e86e409d2d530113c6c7314a7))
* **android:** read and search conversations through the node ([#1820](https://github.com/KinjiKawaguchi/agency/issues/1820)) ([70cd519](https://github.com/KinjiKawaguchi/agency/commit/70cd5195b51bda3987cf76cda5a3d392456a3409))
* **android:** read conversations and mark visible replies ([#1856](https://github.com/KinjiKawaguchi/agency/issues/1856)) ([2097412](https://github.com/KinjiKawaguchi/agency/commit/209741216a73d83c629f342874242def4d84b342))
* **android:** send unreached decisions again and align their words ([#2351](https://github.com/KinjiKawaguchi/agency/issues/2351)) ([40c196c](https://github.com/KinjiKawaguchi/agency/commit/40c196c58deb29cc10cc0393dfc1334dbe0f43da))
* **android:** show the organization unit tree ([#2240](https://github.com/KinjiKawaguchi/agency/issues/2240)) ([63dab66](https://github.com/KinjiKawaguchi/agency/commit/63dab66115e3ddc0b409508a596080def49e795f))
* **android:** show the talk list with node search ([#1848](https://github.com/KinjiKawaguchi/agency/issues/1848)) ([ae2a12b](https://github.com/KinjiKawaguchi/agency/commit/ae2a12b7885f404cd3125bab8d839ed0f202b373))
* **android:** validate organization charts before drawing the tree ([#2234](https://github.com/KinjiKawaguchi/agency/issues/2234)) ([2f92f31](https://github.com/KinjiKawaguchi/agency/commit/2f92f315ec53477603259bdc4334baffaca496ea))
* **desktop:** give the desktop the web's root change words ([#1816](https://github.com/KinjiKawaguchi/agency/issues/1816)) ([2f5cc50](https://github.com/KinjiKawaguchi/agency/commit/2f5cc507c8aa6323a544dbd843b7b85ed6de2558))
* **web:** drop the inbox's count sentence ([#2032](https://github.com/KinjiKawaguchi/agency/issues/2032)) ([842d347](https://github.com/KinjiKawaguchi/agency/commit/842d3471614d6a55c4b5756b22d280400551dec2))


### Bug fixes

* **android:** attribute mocks and clarify their dark frame ([#1692](https://github.com/KinjiKawaguchi/agency/issues/1692)) ([77451ae](https://github.com/KinjiKawaguchi/agency/commit/77451aeb3d49f751c4108b7c65ba84a69e9b4bfa))
* **android:** bound unit tree traversal for repeated ids ([#2250](https://github.com/KinjiKawaguchi/agency/issues/2250)) ([e99aec0](https://github.com/KinjiKawaguchi/agency/commit/e99aec007234c28863846684ad1d2fbce32aa9c0))
* **android:** build the host library with a profile the CI cache key reads ([#2616](https://github.com/KinjiKawaguchi/agency/issues/2616)) ([3d4aa6a](https://github.com/KinjiKawaguchi/agency/commit/3d4aa6a2183785c8642be52cd0c82b3d48ef8e2a))
* **android:** compare author-qualified mock headings ([#1758](https://github.com/KinjiKawaguchi/agency/issues/1758)) ([3f6b511](https://github.com/KinjiKawaguchi/agency/commit/3f6b511daea287805bc38c52f68a392c77db8ce9))
* **android:** discard corrupt outboxes on confirmed disconnect ([#1705](https://github.com/KinjiKawaguchi/agency/issues/1705)) ([91559e5](https://github.com/KinjiKawaguchi/agency/commit/91559e5eac6262487d82356e86added8e0f8fc46))
* **android:** hide partial inbox counts ([#2330](https://github.com/KinjiKawaguchi/agency/issues/2330)) ([54fafcc](https://github.com/KinjiKawaguchi/agency/commit/54fafcc9e810ace91d98748d36de79a9f0b47b86))
* **android:** keep partial talk words aligned with web ([#2158](https://github.com/KinjiKawaguchi/agency/issues/2158)) ([09b50e4](https://github.com/KinjiKawaguchi/agency/commit/09b50e454b318e856996836d23f1b5fa0dd86a36))
* **android:** the message text rule, unpaired surrogates included, before a composer signs ([#2879](https://github.com/KinjiKawaguchi/agency/issues/2879)) ([6d1dd65](https://github.com/KinjiKawaguchi/agency/commit/6d1dd65d2b89f5e42f120611a8de0370c146689e))
* **android:** wait out a plugin repository that fails for minutes ([#2703](https://github.com/KinjiKawaguchi/agency/issues/2703)) ([cefecfc](https://github.com/KinjiKawaguchi/agency/commit/cefecfc5edfa353ee628338ddba1906f8258d8c7))
* **ci:** a 429 from a repository is waited out, not asked again for everything ([#2843](https://github.com/KinjiKawaguchi/agency/issues/2843)) ([26bdd5b](https://github.com/KinjiKawaguchi/agency/commit/26bdd5b6edb12bd0975d3add30072bdab651c2bc)), closes [#2826](https://github.com/KinjiKawaguchi/agency/issues/2826)
* **ci:** no shell script pipes into a reader that stops early ([#2594](https://github.com/KinjiKawaguchi/agency/issues/2594)) ([88afadf](https://github.com/KinjiKawaguchi/agency/commit/88afadff94be4e13d17155eb78632738d453bdfa))
* **deps:** update dependency org.robolectric:robolectric to v4.18.1 ([#2691](https://github.com/KinjiKawaguchi/agency/issues/2691)) ([5ca3182](https://github.com/KinjiKawaguchi/agency/commit/5ca3182496f5e2b8857627f63e3d85dd4bc30767))
* **deps:** update kotlinx-coroutines monorepo to v1.11.0 ([#2711](https://github.com/KinjiKawaguchi/agency/issues/2711)) ([a7abbf1](https://github.com/KinjiKawaguchi/agency/commit/a7abbf1ed0e602df88d2d7fdf503001a9250aee8))
* **proto:** take only low-s P-256 signatures ([#1911](https://github.com/KinjiKawaguchi/agency/issues/1911)) ([4b21aea](https://github.com/KinjiKawaguchi/agency/commit/4b21aea81296b94a19d9abb50ac6c01005946072))
* **web:** name the inbox's menu entry Inbox in English ([#2257](https://github.com/KinjiKawaguchi/agency/issues/2257)) ([74fb345](https://github.com/KinjiKawaguchi/agency/commit/74fb345023e78de2ca08e7f59afcec0d7f4728d4))
* **web:** name who turns messages on, not a screen no client has ([#2260](https://github.com/KinjiKawaguchi/agency/issues/2260)) ([072dd6f](https://github.com/KinjiKawaguchi/agency/commit/072dd6f80ebaf9c89b47968e2eb82b028aaa40c2))
* **web:** the confirmation says it is asked every time ([#2171](https://github.com/KinjiKawaguchi/agency/issues/2171)) ([78e497a](https://github.com/KinjiKawaguchi/agency/commit/78e497ac2afb960cf6e319089f99765ac6dec675))


### Refactoring

* **android:** the inbox holds its read in Reading ([#2727](https://github.com/KinjiKawaguchi/agency/issues/2727)) ([566d35b](https://github.com/KinjiKawaguchi/agency/commit/566d35b58af4a9326edde2d5b45322164617d087))


### Documentation

* **android:** split module notes from root README ([#2439](https://github.com/KinjiKawaguchi/agency/issues/2439)) ([99a5611](https://github.com/KinjiKawaguchi/agency/commit/99a56114637a2eed14628281939f12d1ce74d68c))
