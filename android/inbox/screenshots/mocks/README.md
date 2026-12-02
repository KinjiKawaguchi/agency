# Explanation mock captures

These images show the real Android WebView inside the explanation component,
at 390 dp and 900 dp, in light and dark themes. The sample is fictional.
The HTML supplies its own white background in both themes.

Captured from `b3d95af9` by the Linux emulator in
[run 46901333850](https://github.com/KinjiKawaguchi/agency/actions/runs/46901333850).
The capture gate checks both the native request heading and the HTML card.
The same run passed the hostile-page network and navigation check.

| Width | Light | Dark |
| --- | --- | --- |
| Phone, 390 dp | [Image](phone-light.png) | [Image](phone-dark.png) |
| Wide, 900 dp | [Image](wide-light.png) | [Image](wide-dark.png) |

Run `android/inbox/tools/mock-emulator.sh` on a disposable Linux runner with KVM
after building `:inbox:assembleDebugAndroidTest -Pcompose=true` to regenerate.
