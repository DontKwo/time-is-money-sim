# Frequently Asked Questions

## General & Modeling

### 1. Is this financial advice?
No. It is a calculator for learning and planning. Check important decisions with a qualified professional.

### 2. Which tax year and country are modeled?
US federal only. The footer shows the tax year in use. State tax is a flat rate or brackets you enter manually.

### 3. Why did my antivirus or OS flag the download?
The binary is compiled natively in Rust with Tauri and is not commercially code-signed. Verify the SHA-256 checksum in [Desktop Installation Guide](INSTALLATION.md#verifying-a-download) or build from source with Cargo ([Developer Guide](DEVELOPMENT.md)).

### 4. Does it need Python or the internet?
No. Desktop and CLI builds are standalone native binaries with embedded defaults and scenarios, and Live Web runs completely offline inside a local browser WebAssembly Worker.

### 5. Where is my data?
Scenario YAML files live wherever you export them. Browser and desktop preferences stay local (`localStorage` on Live Web/Android, WebView storage on Desktop).

### 6. Can it backtest against historical markets?
Yes. Select the historical backtest view in Compare or run `lifesim --backtest <scenario.yaml>` to test every rolling cohort from 1928 through 2025.

### 7. What tax years are supported?
Built-in 2025 and 2026 IRS federal brackets, standard deductions, capital gains thresholds, and SSA wage limits.

## Related Documentation

- [Project Overview](../README.md)
- [User Guide](USER_GUIDE.md)
- [Desktop Installation Guide](INSTALLATION.md)
- [Configuration Reference](CONFIG_REFERENCE.md)
- [System Architecture](ARCHITECTURE.md)
- [Developer Guide](DEVELOPMENT.md)
- [Security Policy](../SECURITY.md)
