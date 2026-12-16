# Frequently Asked Questions

## General & Modeling

### 1. Is this financial advice?
No. It is a calculator for learning and planning. Check important decisions with a qualified professional.

### 2. Which tax year and country are modeled?
US federal only. The footer shows the tax year in use. State tax is a flat rate or brackets you enter manually.

### 3. Why did my antivirus or OS flag the download?
The app is packed into one file with PyInstaller and is not code signed. Some scanners flag that pattern. Verify the SHA-256 checksum in [Desktop Installation Guide](INSTALLATION.md#verifying-a-download) or run from source with `uv` ([Developer uv Installation Guide](UV_INSTALLATION.md)).

### 4. Why is the first start slow?
The single-file build unpacks itself on each start. The first image export also builds a Matplotlib font cache once.

### 5. Where is my data?
Scenario YAML files live wherever you save them. Preferences and the last Scenario Studio session stay in your app data folder:
- Windows: `%LOCALAPPDATA%\TimeIsMoneySim`
- macOS: `~/Library/Application Support/TimeIsMoneySim`
- Linux: `~/.config/TimeIsMoneySim`

Deleting that folder resets saved preferences and Studio session state.

### 6. Does it need the internet?
No. The app makes no network requests. Its window is drawn by the Edge or Chrome already installed on your computer, and that browser's own background activity is outside the app's control.

### 7. Can it backtest against historical markets?
Not yet. It projects forward with fixed or random returns. Track planned historical market backtesting in [Issue #8](https://github.com/DontKwo/time-is-money-sim/issues/8).

## Related Documentation

- [Project Overview](../README.md)
- [User Guide](USER_GUIDE.md)
- [Desktop Installation Guide](INSTALLATION.md)
- [Configuration Reference](CONFIG_REFERENCE.md)
- [System Architecture](ARCHITECTURE.md)
- [Developer Guide](DEVELOPMENT.md)
- [Security Policy](../SECURITY.md)
