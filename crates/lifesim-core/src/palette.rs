pub(crate) const PALETTE: [&str; 8] = [
    "#2563eb", "#059669", "#d97706", "#7c3aed", "#dc2626", "#0891b2", "#db2777", "#4f46e5",
];

#[cfg(not(target_arch = "wasm32"))]
pub(crate) const HTML_REPORT_STYLE: &str = "body{font-family:system-ui,sans-serif;margin:24px;color:#0f172a}\
.cards{display:flex;flex-wrap:wrap;gap:12px;margin-bottom:24px}\
.card{border:1px solid #cbd5e1;border-radius:6px;padding:12px;min-width:160px;flex:1}\
table{width:100%;border-collapse:collapse;margin-bottom:24px}\
th,td{border:1px solid #cbd5e1;padding:6px 10px;text-align:left}\
th{background:#f1f5f9}";
