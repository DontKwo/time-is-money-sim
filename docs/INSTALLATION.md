# Desktop Installation Guide

Install and run TimeIsMoneySim without a toolchain or browser setup.

---

## Platform Installation Instructions

### Windows

1. Download `TimeIsMoneySim-Windows.exe` (single portable desktop app) or `lifesim-Windows.exe` (standalone CLI) from [Latest Releases](https://github.com/DontKwo/time-is-money-sim/releases/latest).
2. Double-click `TimeIsMoneySim-Windows.exe` to open the desktop application.
3. If **Microsoft Defender SmartScreen** displays *"Windows protected your PC"*:
   - Click **More info**.
   - Confirm the download came from `DontKwo/time-is-money-sim`, then click **Run anyway** at your own discretion.
4. Alternative unblock method: Right-click `TimeIsMoneySim-Windows.exe` -> **Properties** -> check **Unblock** under Security -> click **Apply** and **OK**.

### macOS

Prebuilt macOS downloads are not published. On macOS, compile and launch natively from source using Cargo and Node.js by following the [Developer Guide](DEVELOPMENT.md).

### Linux

Requires WebKitGTK 4.1 on desktop Linux (`libwebkit2gtk-4.1-0`).

1. Download `TimeIsMoneySim-Linux.tar.gz` (desktop app) or `lifesim-Linux.tar.gz` (standalone CLI) from [Latest Releases](https://github.com/DontKwo/time-is-money-sim/releases/latest).
2. Extract the archive (`tar -xzf TimeIsMoneySim-Linux.tar.gz`).
3. Ensure executable permissions (`chmod +x time-is-money-sim`) and launch the binary.

### Android & Live Web

- **Android APK**: Download `TimeIsMoneySim-Android.apk` from [Latest Releases](https://github.com/DontKwo/time-is-money-sim/releases/latest) and follow the [Android APK Installation Guide](APK_INSTALLATION.md).
- **Live Web App**: Run immediately in any browser at [https://dontkwo.github.io/time-is-money-sim/](https://dontkwo.github.io/time-is-money-sim/). <!-- noqa: 26 -->

---

## Verifying a Download

Every release includes `SHA256SUMS.txt`. Check the SHA-256 hash before launching an executable:

```powershell
Get-FileHash TimeIsMoneySim-Windows.exe -Algorithm SHA256
```

```bash
sha256sum -c SHA256SUMS.txt --ignore-missing
```

---

## Safety & Authenticity Warning

- **Official `main` Releases Only**: Download TimeIsMoneySim exclusively from [DontKwo/time-is-money-sim Releases](https://github.com/DontKwo/time-is-money-sim/releases/latest).
- **Fork Warning**: Never download builds from forked repositories unless you have verified the source code yourself and know they do not contain malware. Only official `main` releases are maintained by the author, and I make no promises.
- **Bypassing Security Prompts**: Because independent open-source executables do not carry paid commercial signing certificates, Windows SmartScreen may warn that the app is unrecognized or potentially unsafe. Bypassing these warnings is strictly at your own discretion, and the software is provided "AS IS" with zero liability.

---

## Related Documentation

- [Project Overview](../README.md)
- [User Guide](USER_GUIDE.md)
- [Frequently Asked Questions](FAQ.md)
- [Developer Guide](DEVELOPMENT.md)
- [Security Policy](../SECURITY.md)
- [MIT License](../LICENSE)
