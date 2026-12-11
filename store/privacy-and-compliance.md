# Privacy, rating and compliance answers

The answers both stores ask for, and why each is true. Check them against the code when the apps change.

## App Store Connect

- **App Privacy → Data collection:** "No, we do not collect data from this app." The Swift shell has no networking or analytics code; the Rust core depends only on serde, serde_json and uniffi; the protocol crate has no dependencies. Check the release binary for socket imports before each submission.
- **Microphone:** used only while the Receive screen listens, after the person taps Start listening; samples are decoded in memory and discarded. `NSMicrophoneUsageDescription` says so.
- **Privacy manifest** (`PrivacyInfo.xcprivacy` in the app bundle): NSPrivacyTracking false, no collected data types, no tracking domains; required-reason APIs as the code uses them (UserDefaults CA92.1; file timestamps C617.1 from Rust's standard library).
- **Export compliance:** `ITSAppUsesNonExemptEncryption = NO` (no encryption; only checksums and error-correcting codes: ggwave's Reed–Solomon code and a fountain code).
- **Age rating:** "None" for every question → 4+. Unrestricted web access: No (links open in Safari).
- **Category:** Utilities; secondary Productivity.
- **Price and availability:** to be decided by the account holder. China mainland needs an ICP number.
- **EU DSA:** trader, MONDAY LABS LTD, with the company address, phone and email.

## Google Play Console

- **Data safety:** "No" to collecting or sharing any user data. The merged manifest has no INTERNET permission (RECORD_AUDIO and VIBRATE); no network or analytics libraries.
- **Content rating (IARC):** "Utility, productivity, communication or other"; "No" to every content question.
- **Target audience:** 13 and over; not designed for children.
- **Ads:** No.
- **App access:** restricted functionality, instructions in `review-notes.md`.
- **Category:** Tools.

## Both

- Privacy policy: https://sonocode.link/privacy (the website's; it states that the microphone is processed locally and nothing is uploaded).
