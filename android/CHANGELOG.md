# Changelog

## [0.1.0](https://github.com/KinjiKawaguchi/agency/compare/android-v0.0.1...android-v0.1.0) (2026-12-05)


### ⚠ BREAKING CHANGES

* **proto:** a node refuses a P-256 signature with the high s. The iPhone and Mac apps before 0.4.0 and the Android app before its release with agency#1458 sign with it about half the time; set oldestApp to those releases when upgrading.

### Features

* **android:** a reading type that cannot be shown as none ([#2104](https://github.com/KinjiKawaguchi/agency/issues/2104)) ([2fd46ed](https://github.com/KinjiKawaguchi/agency/commit/2fd46edd9c46a3de9cd7ff1120e156972c6ac751))
* **android:** add the inbox item screen ([#1336](https://github.com/KinjiKawaguchi/agency/issues/1336)) ([f8d9148](https://github.com/KinjiKawaguchi/agency/commit/f8d9148ff30924010dfd73a177a4aca7e32c9172))
* **android:** add the searchable Compose inbox list ([#1330](https://github.com/KinjiKawaguchi/agency/issues/1330)) ([e214f00](https://github.com/KinjiKawaguchi/agency/commit/e214f0027e0961e51e0f96351f36f96be3b28820))
* **android:** admit browser callbacks and protect sign-in ([#1567](https://github.com/KinjiKawaguchi/agency/issues/1567)) ([08dda93](https://github.com/KinjiKawaguchi/agency/commit/08dda9340b67d16093c8251cb15ab9e2dd3d22fc))
* **android:** bind decision signing to biometric authorization ([#1458](https://github.com/KinjiKawaguchi/agency/issues/1458)) ([cfa597b](https://github.com/KinjiKawaguchi/agency/commit/cfa597b4dc472907ac40d955212e407b63794866))
* **android:** bind sign-in exchange to a verified home node ([#1554](https://github.com/KinjiKawaguchi/agency/issues/1554)) ([38fdb7c](https://github.com/KinjiKawaguchi/agency/commit/38fdb7c3f0847922fd5a6a01d5030a862e86f6e9))
* **android:** confirm inbox decisions and retain failed drafts ([#1393](https://github.com/KinjiKawaguchi/agency/issues/1393)) ([84d5c6a](https://github.com/KinjiKawaguchi/agency/commit/84d5c6a53e4748aba4fe9b4153fe6e2254127e03))
* **android:** distinguish refused and retryable decisions ([#1408](https://github.com/KinjiKawaguchi/agency/issues/1408)) ([f70cb79](https://github.com/KinjiKawaguchi/agency/commit/f70cb79e388296836c3530d1e3aba66e6552decd))
* **android:** explain comments over the character limit ([#1448](https://github.com/KinjiKawaguchi/agency/issues/1448)) ([6672c60](https://github.com/KinjiKawaguchi/agency/commit/6672c602a9c1d21f5a8e6fc1bce53610a575839f))
* **android:** keep inbox decisions within reach at every width ([#1355](https://github.com/KinjiKawaguchi/agency/issues/1355)) ([4c39752](https://github.com/KinjiKawaguchi/agency/commit/4c39752999437a4bfa607ff86ff97889870f5388))
* **android:** launch the inbox and enroll hardware devices ([#1368](https://github.com/KinjiKawaguchi/agency/issues/1368)) ([65d8d5d](https://github.com/KinjiKawaguchi/agency/commit/65d8d5d85a221f718573f639a1f89854e77d084b))
* **android:** read and search conversations through the node ([#1820](https://github.com/KinjiKawaguchi/agency/issues/1820)) ([70cd519](https://github.com/KinjiKawaguchi/agency/commit/70cd5195b51bda3987cf76cda5a3d392456a3409))
* **android:** read conversations and mark visible replies ([#1856](https://github.com/KinjiKawaguchi/agency/issues/1856)) ([2097412](https://github.com/KinjiKawaguchi/agency/commit/209741216a73d83c629f342874242def4d84b342))
* **android:** read inbox snapshots and check node enrollment ([#1283](https://github.com/KinjiKawaguchi/agency/issues/1283)) ([bfb07be](https://github.com/KinjiKawaguchi/agency/commit/bfb07beb3230b5ee1c6b7790fc365a82afe896fe))
* **android:** render rich request explanations ([#1381](https://github.com/KinjiKawaguchi/agency/issues/1381)) ([3d58cc9](https://github.com/KinjiKawaguchi/agency/commit/3d58cc91d3c00ce39ef48f0125c9ab9a60271077))
* **android:** send retained decisions from the inbox ([#1474](https://github.com/KinjiKawaguchi/agency/issues/1474)) ([3d844ba](https://github.com/KinjiKawaguchi/agency/commit/3d844ba2ae515847703e73e909f2dcda63e867b1))
* **android:** share two-phase envelope signing with Kotlin ([#1277](https://github.com/KinjiKawaguchi/agency/issues/1277)) ([ac7ecac](https://github.com/KinjiKawaguchi/agency/commit/ac7ecacb15db736bc65d3d7e43485e092a396a37))
* **android:** show sandboxed mocks inside explanations ([#1670](https://github.com/KinjiKawaguchi/agency/issues/1670)) ([1692720](https://github.com/KinjiKawaguchi/agency/commit/16927206c34ff9940bdb6ce8cae3cd4595af1232))
* **android:** show the talk list with node search ([#1848](https://github.com/KinjiKawaguchi/agency/issues/1848)) ([ae2a12b](https://github.com/KinjiKawaguchi/agency/commit/ae2a12b7885f404cd3125bab8d839ed0f202b373))
* **android:** validate organization charts before drawing the tree ([#2234](https://github.com/KinjiKawaguchi/agency/issues/2234)) ([2f92f31](https://github.com/KinjiKawaguchi/agency/commit/2f92f315ec53477603259bdc4334baffaca496ea))
* **android:** warn before discarding waiting decisions ([#1524](https://github.com/KinjiKawaguchi/agency/issues/1524)) ([cc2aa8b](https://github.com/KinjiKawaguchi/agency/commit/cc2aa8bb3bf4dbbcb0ad4a54a4af9415eadd5d20))
* **desktop:** give the desktop the web's root change words ([#1816](https://github.com/KinjiKawaguchi/agency/issues/1816)) ([2f5cc50](https://github.com/KinjiKawaguchi/agency/commit/2f5cc507c8aa6323a544dbd843b7b85ed6de2558))
* **web:** drop the inbox's count sentence ([#2032](https://github.com/KinjiKawaguchi/agency/issues/2032)) ([842d347](https://github.com/KinjiKawaguchi/agency/commit/842d3471614d6a55c4b5756b22d280400551dec2))
* **web:** the inbox in the redesign's flat look ([#1588](https://github.com/KinjiKawaguchi/agency/issues/1588)) ([f75d18c](https://github.com/KinjiKawaguchi/agency/commit/f75d18cbb723c541366d016aca3e3a51db73e026))


### Bug fixes

* **android:** attribute mocks and clarify their dark frame ([#1692](https://github.com/KinjiKawaguchi/agency/issues/1692)) ([77451ae](https://github.com/KinjiKawaguchi/agency/commit/77451aeb3d49f751c4108b7c65ba84a69e9b4bfa))
* **android:** compare author-qualified mock headings ([#1758](https://github.com/KinjiKawaguchi/agency/issues/1758)) ([3f6b511](https://github.com/KinjiKawaguchi/agency/commit/3f6b511daea287805bc38c52f68a392c77db8ce9))
* **android:** discard corrupt outboxes on confirmed disconnect ([#1705](https://github.com/KinjiKawaguchi/agency/issues/1705)) ([91559e5](https://github.com/KinjiKawaguchi/agency/commit/91559e5eac6262487d82356e86added8e0f8fc46))
* **android:** keep development admission out of release ([#1434](https://github.com/KinjiKawaguchi/agency/issues/1434)) ([7d73dd7](https://github.com/KinjiKawaguchi/agency/commit/7d73dd7ff09d1da835e37e0d81a34384f9fd7cd5))
* **android:** keep partial talk words aligned with web ([#2158](https://github.com/KinjiKawaguchi/agency/issues/2158)) ([09b50e4](https://github.com/KinjiKawaguchi/agency/commit/09b50e454b318e856996836d23f1b5fa0dd86a36))
* **android:** recover unreadable sign-in without discarding it ([#1630](https://github.com/KinjiKawaguchi/agency/issues/1630)) ([533806d](https://github.com/KinjiKawaguchi/agency/commit/533806d8b9e8915d669947fe35a6759e0369b792))
* **android:** require unlock to use admission encryption keys ([#1582](https://github.com/KinjiKawaguchi/agency/issues/1582)) ([eca0b48](https://github.com/KinjiKawaguchi/agency/commit/eca0b489df356412148ee07855b751f9a8683253))
* **ci:** retry transient Android dependency fetch failures ([#1702](https://github.com/KinjiKawaguchi/agency/issues/1702)) ([e4e2e82](https://github.com/KinjiKawaguchi/agency/commit/e4e2e82b615d2af46113c2f35c4f811a26268a56))
* **deps:** update dependency androidx.activity:activity-compose to v1.13.0 ([#1710](https://github.com/KinjiKawaguchi/agency/issues/1710)) ([cd393fc](https://github.com/KinjiKawaguchi/agency/commit/cd393fc59630c36f7bb2bde42d6bee0c2cbadb19))
* **deps:** update dependency com.android.tools.screenshot:screenshot-validation-api to v0.0.1-alpha17 ([#1340](https://github.com/KinjiKawaguchi/agency/issues/1340)) ([b90955d](https://github.com/KinjiKawaguchi/agency/commit/b90955db95fd9e10f5601ef71909f5df7c02fd51))
* **deps:** update dependency org.jetbrains.kotlinx:kotlinx-serialization-json to v1.13.0 ([#1310](https://github.com/KinjiKawaguchi/agency/issues/1310)) ([294dc81](https://github.com/KinjiKawaguchi/agency/commit/294dc816fe22348410c19421162dc3262e4ef58a))
* **proto:** refuse the Unicode tag characters outside three subdivision flags ([#1423](https://github.com/KinjiKawaguchi/agency/issues/1423)) ([ff6ac36](https://github.com/KinjiKawaguchi/agency/commit/ff6ac36906e8212e1835338b5b49fdec76a3c7c3))
* **proto:** take only low-s P-256 signatures ([#1911](https://github.com/KinjiKawaguchi/agency/issues/1911)) ([4b21aea](https://github.com/KinjiKawaguchi/agency/commit/4b21aea81296b94a19d9abb50ac6c01005946072))
* **web:** name who turns messages on, not a screen no client has ([#2260](https://github.com/KinjiKawaguchi/agency/issues/2260)) ([072dd6f](https://github.com/KinjiKawaguchi/agency/commit/072dd6f80ebaf9c89b47968e2eb82b028aaa40c2))
* **web:** tell where the list is on the empty detail pane ([#1612](https://github.com/KinjiKawaguchi/agency/issues/1612)) ([93ca888](https://github.com/KinjiKawaguchi/agency/commit/93ca888a1201d3b7960fcba57f819bb56199dabd))
