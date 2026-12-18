# Desktop Installation Guide

Install and run TimeIsMoneySim without Python or command-line tools.

---

## Platform Installation Instructions

### Windows

1. Download `TimeIsMoneySim-Windows.exe` (single portable file) or `TimeIsMoneySim-Windows-FastStart.zip` (unzipped folder build for faster cold start) from [Latest Releases](https://github.com/DontKwo/time-is-money-sim/releases/latest).
2. Double-click `TimeIsMoneySim-Windows.exe` to open the desktop application.
3. If **Microsoft Defender SmartScreen** displays *"Windows protected your PC"*:
   - Click **More info**.
   - Confirm the download came from `DontKwo/time-is-money-sim`, then click **Run anyway** at your own discretion.
4. Alternative unblock method: Right-click `TimeIsMoneySim-Windows.exe` -> **Properties** -> check **Unblock** under Security -> click **Apply** and **OK**.

### macOS

Built natively for both Apple Silicon (`TimeIsMoneySim-macOS.zip`) and Intel x86_64 Macs (`TimeIsMoneySim-macOS-Intel.zip`).

1. Download `TimeIsMoneySim-macOS.zip` (Apple Silicon) or `TimeIsMoneySim-macOS-Intel.zip` (Intel Mac) from [Latest Releases](https://github.com/DontKwo/time-is-money-sim/releases/latest).
2. Unzip the archive and drag **`TimeIsMoneySim.app`** into **Applications**.
3. On macOS Sonoma and Sequoia, approve independently published apps in **System Settings**:
   - Double-click **`TimeIsMoneySim`** once so macOS registers the blocked prompt, then click **OK** (or **Done**).
   - Open **System Settings** -> **Privacy & Security** -> **Security** -> click **Open Anyway** and confirm with your password or Touch ID.
4. Developer Terminal Alternative: run `xattr -cr /Applications/TimeIsMoneySim.app`, then launch normally.

### Linux

Needs Chrome, Chromium, or Edge for the app window. Without one installed, the app opens in your default browser and displays a **Quit** button in the footer.

1. Download `TimeIsMoneySim-Linux.tar.gz` from [Latest Releases](https://github.com/DontKwo/time-is-money-sim/releases/latest).
2. Extract the archive (`tar -xzf TimeIsMoneySim-Linux.tar.gz`).
3. Ensure executable permissions (`chmod +x TimeIsMoneySim-Linux`) and launch the binary.

### Android & Live Web

- **Android APK**: Download `TimeIsMoneySim-Android.apk` from [Latest Releases](https://github.com/DontKwo/time-is-money-sim/releases/latest) and follow the [Android APK Installation Guide](APK_INSTALLATION.md).
- **Live Web App**: Run immediately in any browser at [https://dontkwo.github.io/time-is-money-sim/](https://dontkwo.github.io/time-is-money-sim/). <!-- noqa: 26 -->

---

## Verifying a Download

Every release includes `SHA256SUMS.txt` and `TimeIsMoneySim-sbom.spdx.json`. Check the SHA-256 hash before launching an executable:

```powershell
Get-FileHash TimeIsMoneySim-Windows.exe -Algorithm SHA256
```

```bash
sha256sum -c SHA256SUMS.txt --ignore-missing
```

```bash
shasum -a 256 TimeIsMoneySim-macOS.zip
```

---

## Safety & Authenticity Warning

- **Official `main` Releases Only**: Download TimeIsMoneySim exclusively from [DontKwo/time-is-money-sim Releases](https://github.com/DontKwo/time-is-money-sim/releases/latest).
- **Fork Warning**: Never download builds from forked repositories unless you have verified the source code yourself and know they do not contain malware. Only official `main` releases are maintained by the author, and I make no promises.
- **Bypassing Security Prompts**: Because independent open-source executables do not carry paid commercial signing certificates, Windows and macOS will warn that the app is unrecognized or potentially unsafe. Bypassing these warnings is strictly at your own discretion, and the software is provided "AS IS" with zero liability.

---

## Related Documentation

- [Project Overview](../README.md)
- [User Guide](USER_GUIDE.md)
- [Frequently Asked Questions](FAQ.md)
- [Developer Guide](DEVELOPMENT.md)
- [Security Policy](../SECURITY.md)
- [MIT License](../LICENSE)
