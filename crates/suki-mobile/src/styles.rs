/// Theme palette tokens for pure-Rust Dioxus components.
#[allow(dead_code)]
pub mod theme {
    pub const PLUM: &str = "#6e384b";
    pub const PLUM_DEEP: &str = "#3e202d";
    pub const CREAM: &str = "#faf7f2";
    pub const SURFACE: &str = "#ffffff";
    pub const SURFACE_ALT: &str = "#f6f0ea";
    pub const TERRACOTTA: &str = "#d96b52";
    pub const CORAL: &str = "#b85c4f";
    pub const FOREST: &str = "#1f6e52";
    pub const SAGE_BG: &str = "#e5f2ec";
    pub const WARN_BG: &str = "#fffbf0";
    pub const WARN_FG: &str = "#785212";
    pub const ALERT_BG: &str = "#fdf0ed";
    pub const ALERT_FG: &str = "#9c2820";
    pub const INK: &str = "#261b1f";
    pub const MUTED: &str = "#74656a";
    pub const BORDER: &str = "#e9dfd8";
    pub const SOFT_BORDER: &str = "#f1e9e3";
}

/// Complete application stylesheet compiled into Rust without an external `.css` file.
pub const STYLESHEET: &str = concat!(
    // Design tokens, reset, typography, and accessible controls
    r#"
:root{
  --bg:#faf7f2;
  --surface:#ffffff;
  --surface-alt:#f6f0ea;
  --plum:#6e384b;
  --plum-hover:#592b3b;
  --plum-deep:#3e202d;
  --coral:#d96b52;
  --sage:#1f6e52;
  --sage-bg:#e5f2ec;
  --ink:#261b1f;
  --muted:#74656a;
  --border:#e9dfd8;
  --hairline:rgba(38,27,31,.085);
  --shadow-sm:0 1px 3px rgba(38,27,31,.05);
  --shadow-md:0 12px 32px -10px rgba(38,27,31,.09);
  --radius-card:1.25rem;
  --radius-ctrl:.78rem;
  font-family:Inter,ui-sans-serif,system-ui,-apple-system,sans-serif;
  color:var(--ink);
  background:var(--bg);
  color-scheme:light;
  -webkit-font-smoothing:antialiased;
}
*{box-sizing:border-box}
body{margin:0;background:var(--bg);color:var(--ink)}
button,input,select,textarea{font:inherit}
button{
  min-height:42px;
  padding:.55rem .95rem;
  border:1px solid var(--border);
  border-radius:var(--radius-ctrl);
  background:var(--surface);
  color:var(--plum);
  font-weight:650;
  cursor:pointer;
  transition:transform .12s ease,background-color .16s ease,border-color .16s ease,box-shadow .16s ease,color .16s ease;
}
button:hover:not(:disabled){background:var(--surface-alt);border-color:#dccdc4}
button:active:not(:disabled){transform:scale(.985)}
button:focus-visible,input:focus-visible,select:focus-visible,textarea:focus-visible,.file-trigger:focus-within{
  outline:3px solid rgba(110,56,75,.25);
  outline-offset:2px;
}
button:disabled{opacity:.48;cursor:default}
button.primary{
  color:#fff;
  background:var(--plum);
  border-color:var(--plum);
  box-shadow:0 4px 12px rgba(110,56,75,.18);
}
button.primary:hover:not(:disabled){background:var(--plum-hover);border-color:var(--plum-hover)}
button.quiet{background:transparent;border-color:transparent;color:var(--plum)}
button.quiet:hover:not(:disabled){background:rgba(110,56,75,.07);border-color:transparent}
h1,h2,h3,p{margin:0 0 .65rem}
h1{font-size:clamp(1.75rem,4vw,2.4rem);line-height:1.08;letter-spacing:-.035em;font-weight:750;color:var(--ink)}
h2{font-size:1.18rem;line-height:1.2;letter-spacing:-.02em;font-weight:700;color:var(--ink)}
h3{font-size:1rem;line-height:1.25;font-weight:680;color:var(--ink)}
p{line-height:1.55}
small,.muted{color:var(--muted)}
.tnum{font-variant-numeric:tabular-nums}
.eyebrow{color:var(--coral);font-weight:800;font-size:.66rem;letter-spacing:.15em;text-transform:uppercase;margin-bottom:.35rem}
"#,
    // Responsive app shell: frosted header, mobile bottom dock, floating notices
    r#"
header{
  position:sticky;
  top:0;
  z-index:15;
  display:flex;
  align-items:center;
  justify-content:space-between;
  gap:.75rem;
  padding:max(.7rem,env(safe-area-inset-top)) max(1rem,calc((100vw - 67rem)/2)) .7rem;
  background:rgba(250,247,242,.88);
  backdrop-filter:blur(14px);
  -webkit-backdrop-filter:blur(14px);
  border-bottom:1px solid var(--hairline);
}
.brand{display:flex;align-items:center;gap:.65rem;color:var(--plum)}
.brand-home{background:transparent;border:0;padding:0;min-height:auto;text-align:left;font-weight:inherit}
.brand-home:hover:not(:disabled){background:transparent}
.brand-logo{display:block;width:3.25rem;height:3.25rem;object-fit:contain}
.brand small,.order-link small{display:block}
.brand small{font-size:.58rem;font-weight:750;letter-spacing:.15em;color:#8e6f75;margin-top:.1rem}
.live-pill{display:inline-flex;align-items:center;gap:.35rem;font-size:.68rem;font-weight:700;color:var(--sage);background:var(--sage-bg);padding:.22rem .55rem;border-radius:2rem}
.live-dot{width:.45rem;height:.45rem;border-radius:50%;background:var(--sage);display:inline-block}
.header-actions{display:flex;align-items:center;gap:.45rem}
.basket-shortcut{
  background:var(--surface);
  border:1px solid var(--border);
  border-radius:2rem;
  font-size:.82rem;
  color:var(--plum);
  box-shadow:var(--shadow-sm);
  display:inline-flex;
  align-items:center;
  gap:.38rem;
}
.basket-shortcut svg{width:1.05rem;height:1.05rem;fill:none;stroke:currentColor;stroke-width:1.8;stroke-linecap:round;stroke-linejoin:round}
.basket-shortcut b{display:inline-grid;place-items:center;background:var(--coral);color:#fff;border-radius:50%;min-width:1.3rem;height:1.3rem;padding:0 .25rem;font-size:.7rem}
nav{
  position:fixed;
  bottom:0;
  left:0;
  right:0;
  z-index:14;
  display:flex;
  align-items:center;
  justify-content:center;
  gap:.2rem;
  padding:.42rem .5rem max(.52rem,env(safe-area-inset-bottom));
  background:rgba(255,253,250,.94);
  backdrop-filter:blur(16px);
  -webkit-backdrop-filter:blur(16px);
  border-top:1px solid var(--hairline);
  box-shadow:0 -8px 28px rgba(38,27,31,.07);
}
nav button{
  flex:1;
  border:0;
  background:transparent;
  color:#8f8185;
  display:flex;
  flex-direction:column;
  align-items:center;
  justify-content:center;
  gap:.18rem;
  font-size:.66rem;
  font-weight:700;
  min-height:3.45rem;
  padding:.25rem .15rem;
  border-radius:.95rem;
  white-space:nowrap;
}
nav button[aria-current=page]{background:#f2e3de;color:var(--plum)}
nav svg{width:1.3rem;height:1.3rem;fill:none;stroke:currentColor;stroke-width:1.75;stroke-linecap:round;stroke-linejoin:round}
main{width:min(100%,69rem);margin:auto;padding:1.15rem 1rem 6.75rem}
@media(min-width:640px){
  nav{
    left:50%;
    right:auto;
    bottom:.85rem;
    transform:translateX(-50%);
    width:min(calc(100% - 2rem),34rem);
    padding:.42rem .55rem;
    border:1px solid var(--hairline);
    border-radius:1.4rem;
    box-shadow:0 14px 36px -8px rgba(38,27,31,.14);
  }
  main{padding:1.35rem 1.25rem 7rem}
}
section{margin:0 0 1.1rem}
.notice{
  background:#fffbf0;
  border:1px solid #ecdcb3;
  color:#6c4c14;
  border-radius:.95rem;
  padding:.72rem .95rem;
  margin:.65rem 0;
  font-size:.88rem;
}
.notice.global{
  display:flex;
  justify-content:space-between;
  align-items:center;
  gap:.75rem;
  margin:0 0 1rem;
  box-shadow:var(--shadow-sm);
}
.notice.global button.quiet{min-height:30px;padding:.15rem .5rem;font-size:1rem;color:#6c4c14}
.retry-row,.connection-banner{
  display:flex;
  justify-content:space-between;
  align-items:center;
  gap:.75rem;
  flex-wrap:wrap;
}
.connection-banner{
  background:#fdf0ed;
  border:1px solid #f0c9c0;
  color:#9c2820;
  border-radius:.95rem;
  padding:.65rem .95rem;
  margin:0 0 .9rem;
  font-size:.86rem;
}
[role=alert]{color:#9c2820;font-weight:550}
"#,
    // Form primitives, cards, buttons, styled file inputs, and layout grids
    r#"
.panel,.empty{
  background:var(--surface);
  border:1px solid var(--hairline);
  border-radius:var(--radius-card);
  padding:1.2rem;
  box-shadow:var(--shadow-sm);
}
.empty{margin-top:1rem}
.line,.actions,.field-pair{display:flex;gap:.65rem;align-items:center;justify-content:space-between}
.actions{justify-content:flex-start;flex-wrap:wrap}
.line h1,.line h2{margin:0}
.heading{margin-bottom:.7rem}
.panel .line,.basket-row{border-bottom:1px solid #f2ebe6;padding:.58rem 0}
.basket-row .line,.panel .line:last-child{border:0}
.panel .order-link{width:100%;text-align:left;margin-top:.65rem;padding:.75rem}
.totals{color:var(--plum);font-size:1.05rem;font-weight:750}
form,fieldset,label{display:grid;gap:.45rem}
fieldset{min-inline-size:0;border:0;margin:0;padding:0;gap:.75rem}
form{gap:.85rem}
form button{justify-self:start}
label{font-weight:620;font-size:.86rem;color:#3d2f34}
.check{display:flex;align-items:center}
input:not([type=checkbox]):not([type=file]),select,textarea{
  width:100%;
  min-height:44px;
  padding:.62rem .8rem;
  border:1px solid #ded3cc;
  border-radius:var(--radius-ctrl);
  background:#fffefd;
  color:var(--ink);
  transition:border-color .15s ease,box-shadow .15s ease,background-color .15s ease;
}
input:not([type=checkbox]):not([type=file]):focus,select:focus,textarea:focus{
  border-color:var(--plum);
  background:var(--surface);
  box-shadow:0 0 0 3px rgba(110,56,75,.14);
  outline:none;
}
textarea{min-height:5.2rem;resize:vertical}
.field-pair>*{min-width:0;flex:1}
.sr-file-input{
  position:absolute;
  width:1px;
  height:1px;
  padding:0;
  margin:-1px;
  overflow:hidden;
  clip:rect(0,0,0,0);
  white-space:nowrap;
  border:0;
}
.file-trigger{
  display:flex;
  align-items:center;
  justify-content:center;
  gap:.5rem;
  padding:.68rem 1rem;
  border:1.5px dashed #d6c5bc;
  border-radius:.9rem;
  background:var(--surface-alt);
  color:var(--plum);
  font-size:.84rem;
  font-weight:650;
  cursor:pointer;
  text-align:center;
  transition:border-color .16s ease,background-color .16s ease;
}
.file-trigger:hover{border-color:var(--plum);background:#f3e9e4}
.badge{
  display:inline-flex;
  align-items:center;
  gap:.35rem;
  border-radius:2rem;
  background:var(--sage-bg);
  color:var(--sage);
  font-size:.74rem;
  font-weight:750;
  padding:.3rem .72rem;
  margin:.2rem 0 .7rem;
}
.pill-tag{
  display:inline-flex;
  align-items:center;
  gap:.3rem;
  border-radius:2rem;
  padding:.24rem .62rem;
  font-size:.72rem;
  font-weight:700;
  background:#f3e8e4;
  color:var(--plum);
}
.pill-tag.ok{background:var(--sage-bg);color:var(--sage)}
.pill-tag.warn{background:#fff4d7;color:#785212}
.pill-tag.bad{background:#fdf0ed;color:#9c2820}
.segmented-tabs{
  display:grid;
  grid-template-columns:repeat(auto-fit,minmax(6rem,1fr));
  gap:.35rem;
  padding:.28rem;
  background:var(--surface-alt);
  border-radius:.95rem;
  border:1px solid var(--hairline);
}
.segmented-tabs button{
  min-height:38px;
  padding:.4rem .75rem;
  border:0;
  border-radius:.7rem;
  background:transparent;
  color:var(--muted);
  font-size:.84rem;
}
.segmented-tabs button[aria-pressed=true]{
  background:var(--surface);
  color:var(--plum);
  box-shadow:var(--shadow-sm);
}
"#,
    // Market, hero, category pills, and product cards
    r#"
.hero{
  min-height:15.5rem;
  padding:clamp(1.5rem,4vw,2.6rem);
  background:linear-gradient(95deg,#3b1d2f 0%,rgba(92,47,68,.88) 52%,rgba(74,39,56,.42) 100%),var(--hero);
  background-size:cover;
  background-position:center;
  border-radius:1.45rem;
  color:#fff;
  display:flex;
  flex-direction:column;
  justify-content:center;
  box-shadow:var(--shadow-md);
}
.hero h1{
  font-family:Georgia,serif;
  font-weight:500;
  letter-spacing:-.04em;
  font-size:clamp(2.2rem,5.5vw,3.8rem);
  max-width:10ch;
  line-height:1.02;
  color:#fff;
}
.hero p{font-size:.94rem;max-width:32ch;color:#fff7f2;margin-top:.25rem}
.hero .eyebrow{color:#f3bfb4;margin-bottom:.6rem}
.hero-location{
  display:inline-flex;
  align-items:center;
  gap:.4rem;
  margin-top:1rem;
  padding:.45rem .82rem;
  background:rgba(255,255,255,.12);
  backdrop-filter:blur(8px);
  border:1px solid rgba(255,255,255,.28);
  border-radius:2rem;
  font-size:.74rem;
  font-weight:700;
  color:#fff;
}
.market{padding:.35rem 0}
.market-intro,.section-heading,.page-title{display:flex;align-items:flex-end;justify-content:space-between;gap:.75rem;flex-wrap:wrap}
.market-intro{margin:1.5rem 0 .9rem}
.market-intro h2,.page-title h1,.account-page h1,.auth-panel h1{
  font-family:Georgia,serif;
  font-size:clamp(1.65rem,4vw,2.2rem);
  font-weight:500;
  letter-spacing:-.035em;
  margin:0;
}
.favorites-link{border:1px solid #eadad6;background:#f7ebe7;font-size:.78rem;white-space:nowrap;border-radius:2rem;color:var(--plum)}
.search-row{
  display:flex;
  align-items:center;
  gap:.45rem;
  background:var(--surface);
  border:1px solid var(--border);
  border-radius:1rem;
  padding:.32rem .38rem .32rem .85rem;
  box-shadow:var(--shadow-sm);
}
.search-icon{font-size:1.45rem;line-height:1;color:#9d888c}
.search-row input:not([type=checkbox]){border:0;outline:0;background:transparent;padding:.48rem .25rem;font-size:.9rem;min-width:0;box-shadow:none}
.search-row input:not([type=checkbox]):focus{box-shadow:none}
.filter-button{background:var(--plum);border-color:var(--plum);color:#fff;border-radius:.72rem;font-size:.78rem;padding:.45rem .9rem}
.filter-drawer{display:grid;gap:.75rem;grid-template-columns:repeat(auto-fit,minmax(12rem,1fr));margin:.8rem 0}
.section-heading{margin:1.5rem 0 .75rem;align-items:center}
.section-heading h3{font-size:1.02rem;margin:0}
.section-heading>span{font-size:.74rem;color:var(--muted)}
.picks-heading{margin-top:1.7rem}
.refresh-link{font-size:.78rem;color:var(--coral)}
.category-list{display:flex;gap:.65rem;overflow-x:auto;padding:.2rem .1rem .55rem;scrollbar-width:thin}
.category{
  flex:0 0 5.5rem;
  display:flex;
  flex-direction:column;
  align-items:center;
  gap:.45rem;
  background:transparent;
  border:0;
  padding:.3rem;
  font-size:.72rem;
  font-weight:650;
  line-height:1.2;
  color:var(--muted);
}
.category:hover:not(:disabled){background:transparent;color:var(--plum)}
.category-icon{
  display:grid;
  place-items:center;
  width:3.85rem;
  height:3.85rem;
  border-radius:1.15rem;
  background:#f3e7e2;
  font-size:1.55rem;
  transition:transform .16s ease,box-shadow .16s ease;
}
.category:hover .category-icon{transform:translateY(-2px)}
.category:nth-child(3n) .category-icon{background:#f5ead9}
.category:nth-child(3n+1) .category-icon{background:#f1e1e6}
.category.active .category-icon{outline:2px solid var(--plum);outline-offset:2px;box-shadow:var(--shadow-sm)}
.category.active{color:var(--plum);font-weight:750}
.product-grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(min(100%,13.25rem),1fr));gap:.95rem;margin-top:.85rem}
.product-card{
  overflow:hidden;
  display:flex;
  flex-direction:column;
  border-radius:1.15rem;
  background:var(--surface);
  border:1px solid var(--hairline);
  box-shadow:var(--shadow-sm);
  transition:transform .18s ease,box-shadow .18s ease;
}
.product-card:hover{transform:translateY(-3px);box-shadow:var(--shadow-md)}
.product-photo{aspect-ratio:4/3;position:relative;background:#f0e8e2;overflow:hidden}
.product-photo img{width:100%;height:100%;object-fit:cover;display:block;transition:transform .25s ease}
.product-card:hover .product-photo img{transform:scale(1.03)}
.heart{
  position:absolute;
  top:.55rem;
  right:.55rem;
  min-width:38px;
  min-height:38px;
  padding:0;
  border:0;
  border-radius:50%;
  background:rgba(255,255,255,.92);
  backdrop-filter:blur(6px);
  box-shadow:0 4px 12px rgba(38,27,31,.14);
  color:#a75d64;
  font-size:1.15rem;
  display:grid;
  place-items:center;
}
.product-info{display:flex;flex-direction:column;flex:1;padding:.9rem}
.product-info small{color:#9a7b77;font-size:.72rem;font-weight:600}
.product-info h3{margin:.18rem 0 .25rem;font-size:.98rem}
.product-info p{font-size:.82rem;margin-bottom:.5rem}
.product-info .line{margin-top:auto;border:0;padding:0}
.product-info .primary{min-width:2.5rem;min-height:36px;padding:.2rem .7rem;border-radius:2rem;font-size:.95rem}
.empty-icon{display:grid;place-items:center;width:4rem;height:4rem;border-radius:1.35rem;background:#f4e5e0;color:#b66d60;font-size:1.8rem;margin:0 auto .85rem}
.market-empty,.state-empty{text-align:center;padding:2.6rem 1.25rem}
.market-empty p,.state-empty p{font-size:.88rem;color:var(--muted);max-width:26rem;margin:.35rem auto 1rem}
"#,
    // Account Hub, Auth, Checkout, Orders, Tracking, Chat, Reviews, and Staff Portals
    r#"
.orders-page,.account-page{padding:.35rem 0}
.page-title{margin:.25rem 0 1.2rem}
.page-description{color:var(--muted);font-size:.88rem}
.account-grid{display:grid;gap:1.15rem;align-items:start}
@media(min-width:860px){.account-grid{grid-template-columns:minmax(17.5rem,21rem) minmax(0,1fr)}}
.profile-card{
  background:var(--surface);
  border:1px solid var(--hairline);
  border-radius:var(--radius-card);
  overflow:hidden;
  box-shadow:var(--shadow-sm);
}
.profile-banner{height:4.5rem;background:linear-gradient(120deg,var(--plum-deep),var(--plum) 62%,#b25852)}
.profile-body{padding:0 1.25rem 1.25rem;margin-top:-2.25rem;display:grid;gap:.75rem}
.profile-avatar{
  display:grid;
  place-items:center;
  width:4.5rem;
  height:4.5rem;
  border-radius:1.25rem;
  background:#f4c0b0;
  color:var(--plum);
  font-size:1.85rem;
  border:3px solid var(--surface);
  box-shadow:var(--shadow-sm);
  overflow:hidden;
}
.profile-avatar img{width:100%;height:100%;object-fit:cover;display:block}
.profile-meta h2{margin:0 0 .15rem;font-size:1.2rem}
.profile-meta p{font-size:.84rem;color:var(--muted);margin:0 0 .4rem;overflow-wrap:anywhere}
.shortcut-grid{display:grid;gap:.75rem;grid-template-columns:1fr}
@media(min-width:520px){.shortcut-grid{grid-template-columns:repeat(2,minmax(0,1fr))}}
.shortcut-card{
  display:flex;
  align-items:center;
  text-align:left;
  gap:.85rem;
  padding:1rem;
  background:var(--surface);
  border:1px solid var(--hairline);
  border-radius:1.1rem;
  box-shadow:var(--shadow-sm);
  color:var(--ink);
}
.shortcut-card:hover:not(:disabled){transform:translateY(-2px);box-shadow:var(--shadow-md);border-color:#decbc3;background:var(--surface)}
.shortcut-card>span:nth-child(2){flex:1;min-width:0}
.shortcut-card strong{display:block;font-size:.94rem;color:var(--ink)}
.shortcut-card small{display:block;margin-top:.15rem;font-size:.76rem;color:var(--muted)}
.shortcut-card b{font-size:1.35rem;color:#b8a5a5}
.account-stack{display:grid;gap:1rem}
.signout{border:1px solid #f0d7d2;color:#9c2820;background:#fdf2ef;width:100%}
.signout:hover:not(:disabled){background:#fbe4df;border-color:#e8c4bd}
.auth-panel{max-width:29rem;margin:1.25rem auto;padding:1.6rem}
.auth-panel h1{margin-top:.15rem}
.checkout-grid,.order-detail-grid{display:grid;gap:1.15rem;align-items:start}
@media(min-width:860px){
  .checkout-grid{grid-template-columns:minmax(0,1.28fr) minmax(19rem,.95fr)}
  .order-detail-grid{grid-template-columns:minmax(0,1.28fr) minmax(19rem,.95fr)}
  .sticky-col{position:sticky;top:5.4rem}
}
.order-search{margin:.85rem 0 .45rem}
.order-tabs{display:flex;overflow-x:auto;gap:.4rem;padding:.45rem 0 .9rem}
.order-tabs button{border:1px solid transparent;background:var(--surface);white-space:nowrap;font-size:.8rem;color:var(--muted);border-radius:2rem;min-height:36px;padding:.35rem .85rem}
.order-tabs button[aria-pressed=true]{background:var(--plum);color:#fff;border-color:var(--plum)}
.order-cards{display:grid;gap:.65rem}
.order-link{
  display:flex;
  align-items:center;
  text-align:left;
  gap:.85rem;
  width:100%;
  border:1px solid var(--hairline);
  background:var(--surface);
  padding:.95rem 1rem;
  border-radius:1.05rem;
  color:var(--ink);
  box-shadow:var(--shadow-sm);
}
.order-link:hover:not(:disabled){transform:translateY(-2px);box-shadow:var(--shadow-md);background:var(--surface)}
.order-mark,.menu-icon{
  display:grid;
  place-items:center;
  width:2.75rem;
  height:2.75rem;
  flex:none;
  border-radius:.9rem;
  background:#f4e5e0;
  color:var(--plum);
  font-size:1.2rem;
}
.order-copy{flex:1;min-width:0}
.order-copy small{display:block;text-transform:capitalize;margin-top:.18rem;font-size:.76rem}
.order-total{font-size:.86rem;white-space:nowrap;color:var(--plum)}
.timeline{padding-left:1.35rem;margin:.5rem 0}
.timeline li{margin-bottom:.55rem;line-height:1.45}
.chat{
  max-height:22rem;
  overflow:auto;
  display:grid;
  gap:.5rem;
  padding:.25rem 0 .85rem;
  border-bottom:1px solid #f0e8e2;
  margin-bottom:.8rem;
}
.chat article{
  background:#f5efe9;
  padding:.7rem .85rem;
  border-radius:1rem 1rem 1rem .25rem;
  margin:0;
  max-width:92%;
}
.chat article.self{
  justify-self:end;
  background:#f2e2de;
  border-radius:1rem 1rem .25rem 1rem;
}
.chat small{margin-left:.45rem;font-size:.72rem}
.chat article p{white-space:pre-wrap;overflow-wrap:anywhere;margin:.25rem 0 0;font-size:.9rem}
.qr{display:block;width:min(14rem,100%);margin:.85rem 0;border-radius:.85rem;border:1px solid var(--hairline)}
.live-map{height:300px;width:100%;border-radius:1rem;overflow:hidden;background:#e7ede5;margin:.75rem 0;border:1px solid var(--hairline)}
.map-legend{font-size:.82rem}
.review-form{border-top:1px solid #f0e8e2;padding:1rem 0}
.rating-stars,.review-tags{display:flex;gap:.4rem;flex-wrap:wrap;margin:.5rem 0}
.rating-stars .star{font-size:1.75rem;color:#c9bdb8;background:transparent;border:0;padding:.15rem;min-height:38px}
.rating-stars .selected{color:#dd8c38}
.review-tags button[aria-pressed=true]{background:var(--sage-bg);color:var(--sage);border-color:transparent}
.applicant dl{display:grid;grid-template-columns:auto minmax(0,1fr);gap:.45rem 1rem}
.applicant dt{color:var(--muted)}
.applicant dd{margin:0;overflow-wrap:anywhere}
.applicant-actions{display:flex;flex-wrap:wrap;gap:.5rem}
.panel article+article{margin-top:.85rem}
summary{cursor:pointer;font-weight:700}
.modal-backdrop{
  position:fixed;
  inset:0;
  z-index:25;
  background:rgba(30,20,25,.48);
  backdrop-filter:blur(5px);
  display:grid;
  place-items:center;
  padding:1rem;
  overflow-y:auto;
}
.modal-backdrop .editor{
  position:relative;
  inset:auto;
  width:min(44rem,100%);
  max-height:90vh;
  overflow:auto;
  margin:0;
  border-radius:1.25rem;
  padding:1.35rem;
  box-shadow:0 24px 64px rgba(30,20,25,.28);
  border:1px solid var(--hairline);
}
.editor-grid{display:grid;grid-template-columns:minmax(0,1fr) minmax(0,1.25fr);gap:1.15rem;align-items:start}
@media(max-width:640px){.editor-grid{grid-template-columns:1fr}}
.photo-preview{
  position:relative;
  aspect-ratio:16/11;
  border-radius:.95rem;
  overflow:hidden;
  border:1.5px dashed #d6c3be;
  background:var(--bg);
  display:grid;
  place-items:center;
}
.photo-preview img{width:100%;height:100%;object-fit:cover;display:block}
.photo-badge{
  position:absolute;
  top:.55rem;
  left:.55rem;
  padding:.24rem .62rem;
  border-radius:2rem;
  font-size:.7rem;
  font-weight:700;
  background:rgba(255,255,255,.94);
  color:var(--plum);
  box-shadow:0 2px 10px rgba(38,27,31,.12);
}
@media(max-width:440px){
  main{padding-inline:.8rem}
  .product-grid{grid-template-columns:repeat(2,minmax(0,1fr));gap:.7rem}
  .hero{min-height:13.5rem}
  .line{flex-wrap:wrap}
}
@media(prefers-reduced-motion:reduce){
  *{transition:none!important}
  .rider-gps-dot.is-live{box-shadow:none}
}
"#,
    // PureRustMap, product photo chips, and rider/vendor operational workspaces
    r#"
.product-photo-placeholder{display:grid;width:100%;height:100%;place-items:center;padding:.75rem;color:var(--muted);font-size:2rem;text-align:center;background:#f0e8e2}
.photo-chip{position:absolute;left:.5rem;bottom:.5rem;max-width:calc(100% - 1rem);padding:.22rem .58rem;border-radius:999px;background:rgba(255,252,250,.94);border:1px solid var(--border);color:#30252a;font-size:.68rem;font-weight:700}
.live-map{position:relative;height:300px;width:100%;border-radius:1rem;overflow:hidden;background:#e7ede5;margin:.75rem 0;border:1px solid var(--hairline)}
.map-tiles{position:absolute;inset:0;pointer-events:none}
.map-tile{position:absolute;width:256px;height:256px;max-width:none;user-select:none;-webkit-user-drag:none;pointer-events:none}
.map-route-svg{position:absolute;left:50%;top:50%;width:1280px;height:768px;transform:translate(-50%,-50%);pointer-events:none;z-index:1}
.map-pin{position:absolute;width:18px;height:18px;border-radius:50%;border:3px solid #fff;box-shadow:0 2px 8px rgba(48,37,42,.35);transform:translate(-50%,-50%);z-index:2}
.map-attribution{position:absolute;left:.5rem;bottom:.5rem;z-index:3;padding:.2rem .4rem;border-radius:.35rem;background:rgba(255,255,255,.92);color:#3c4b53;font-size:.62rem;text-decoration:none}
.map-controls{position:absolute;right:.65rem;bottom:.65rem;display:flex;gap:.35rem;z-index:3}
.map-ctrl-btn{min-width:44px;min-height:44px;padding:0 .65rem;border:1px solid var(--border);border-radius:.75rem;background:rgba(255,255,255,.94);color:var(--plum);font-weight:700;box-shadow:0 3px 12px rgba(48,37,42,.16)}
.map-recenter{font-size:.78rem}
:is(.app-shell--rider,.app-shell--vendor){min-height:100svh;background:#f7f9fa;color:#1f3038;--plum:#0d7480;--plum-hover:#0a5c66;--muted:#5d6b72;--border:rgba(31,48,56,.12)}
:is(.app-shell--rider,.app-shell--vendor) header{background:rgba(247,249,250,.9);border-bottom:1px solid var(--border)}
:is(.app-shell--rider,.app-shell--vendor) .brand small{color:#5d6b72}
:is(.app-shell--rider,.app-shell--vendor) nav{background:rgba(255,255,255,.95);border-top:1px solid var(--border);box-shadow:0 -8px 24px rgba(31,48,56,.06)}
:is(.app-shell--rider,.app-shell--vendor) nav button{color:#5d6b72}
:is(.app-shell--rider,.app-shell--vendor) nav button[aria-current=page]{background:#e5f3f5;color:#0d7480}
:is(.app-shell--rider,.app-shell--vendor) h1,:is(.app-shell--rider,.app-shell--vendor) h2,:is(.app-shell--rider,.app-shell--vendor) h3{font-family:inherit;letter-spacing:-.025em;color:#1f3038}
:is(.app-shell--rider,.app-shell--vendor) .panel,:is(.app-shell--rider,.app-shell--vendor) .empty{border-color:var(--border);border-radius:16px;box-shadow:0 4px 16px rgba(31,48,56,.04)}
:is(.app-shell--rider,.app-shell--vendor) input:not([type=checkbox]):not([type=file]),:is(.app-shell--rider,.app-shell--vendor) select,:is(.app-shell--rider,.app-shell--vendor) textarea{min-height:46px;font-size:15px;border:1px solid rgba(31,48,56,.2);border-radius:10px;color:#1f3038;background:#fff}
:is(.app-shell--rider,.app-shell--vendor) button.primary{min-height:46px;background:#0d7480;border-color:#0d7480;color:#fff;border-radius:999px}
.rider-page{display:grid;gap:.9rem}
.rider-topbar{display:flex;align-items:flex-end;justify-content:space-between;flex-wrap:wrap;gap:.75rem;padding-bottom:.85rem;border-bottom:1px solid var(--border)}
.rider-eyebrow-row{display:flex;align-items:center;gap:.45rem;flex-wrap:wrap;margin-bottom:.25rem}
.rider-eyebrow-row .eyebrow{margin:0;color:#5d6b72}
.rider-pill-tag{display:inline-flex;align-items:center;padding:.24rem .7rem;border-radius:999px;background:#e5f3f5;color:#0d7480;font-size:.72rem;font-weight:700}
.rider-topbar h1{font-weight:600;font-size:clamp(1.65rem,5vw,2.15rem);margin:0 0 .25rem}
.rider-subline{font-size:.82rem;margin:0}
.rider-refresh-btn{border-radius:999px;padding:.55rem 1.05rem;background:#fff;border:1px solid var(--border);color:#1f3038}
.rider-kpis{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:.65rem}
@media(min-width:640px){.rider-kpis{grid-template-columns:repeat(4,minmax(0,1fr))}}
.rider-kpi{background:#fff;border:1px solid var(--border);border-radius:16px;padding:.95rem;display:grid;gap:.2rem}
.rider-kpi--alert{background:#fffbeb;border-color:#fde68a}
.rider-kpi small{font-size:.75rem;font-weight:600;color:var(--muted)}
.rider-kpi strong{font-size:1.45rem;color:#1f3038;font-variant-numeric:tabular-nums;line-height:1.1}
.rider-kpi span{font-size:.75rem}
.rider-active-banner{display:flex;flex-wrap:wrap;align-items:center;justify-content:space-between;gap:.75rem;background:#eef7f8;border:1px solid rgba(13,116,128,.28);border-radius:16px;padding:1rem}
.rider-active-banner__copy{display:grid;gap:.2rem;flex:1 1 12rem;min-width:0}
.rider-active-banner__copy .eyebrow{margin:0;color:#0d7480}
.rider-active-banner__copy strong{font-size:1rem;color:#1f3038;line-height:1.3}
.rider-active-banner__actions{display:flex;flex-wrap:wrap;gap:.5rem;width:100%}
@media(min-width:520px){.rider-active-banner__actions{width:auto}}
.rider-active-banner__actions>*{flex:1 1 0}
.rider-nav-btn{display:inline-flex;align-items:center;justify-content:center;min-height:48px;padding:.55rem 1rem;border:1px solid rgba(31,48,56,.28);border-radius:999px;background:#fff;color:#1f3038;font-weight:650;text-decoration:none;white-space:nowrap}
.rider-gps-card{background:#fff;border:1px solid var(--border);border-radius:16px;display:grid;gap:.55rem}
.rider-gps-card.is-live{background:#f0f9fa;border-color:#0d7480;box-shadow:0 6px 20px rgba(13,116,128,.12)}
.rider-gps-head{display:flex;align-items:center;gap:.45rem;margin-bottom:.2rem}
.rider-gps-head .eyebrow{margin:0;color:#0d7480}
.rider-gps-dot{width:.55rem;height:.55rem;border-radius:50%;background:#9ea7ab;display:inline-block}
.rider-gps-dot.is-live{background:#0d7480;box-shadow:0 0 0 4px rgba(13,116,128,.2)}
.rider-gps-card h2{margin:0;font-size:1.05rem}
.rider-gps-btn{border-radius:999px;padding:.5rem 1.05rem}
.rider-gps-status{margin:0;font-size:.82rem}
.rider-search{margin:0;border-radius:12px;border-color:var(--border)}
.rider-clear-btn{min-width:44px;min-height:44px;font-size:1.25rem;padding:0;color:var(--muted)}
.rider-filters{display:flex;flex-wrap:nowrap;overflow-x:auto;gap:.45rem;padding:.15rem 0;scrollbar-width:thin}
.rider-filters button{flex:0 0 auto;border:1px solid var(--border);background:#fff;border-radius:999px;padding:.45rem .95rem;color:#1f3038}
.rider-filters button[aria-pressed=true]{background:#0d7480;border-color:#0d7480;color:#fff}
.rider-empty-box{margin-top:.25rem}
.rider-queue{display:grid;gap:.85rem}
.rider-card{display:grid;gap:.7rem;border-radius:16px;padding:1.05rem}
.rider-card-top{display:flex;align-items:center;justify-content:space-between;gap:.5rem}
.rider-order-code{font-family:ui-monospace,SFMono-Regular,Menlo,monospace;font-size:.78rem;font-weight:700;color:var(--muted)}
.rider-card-addr{margin:0;font-size:1.08rem;font-weight:600;line-height:1.3;color:#1f3038}
.rider-status{margin:0;text-transform:capitalize;white-space:nowrap;font-size:.74rem;font-weight:700;padding:.28rem .7rem;border-radius:999px}
.rider-status--accent{background:#e5f3f5;color:#0d7480}
.rider-status--warn{background:#fef3c7;color:#92400e}
.rider-status--ok{background:#ecfdf5;color:#065f46}
.rider-status--danger{background:#fef2f2;color:#991b1b}
.rider-mini-steps{display:grid;grid-template-columns:repeat(4,minmax(0,1fr));gap:.35rem}
.rider-mini-step{display:grid;gap:.2rem;text-align:center}
.rider-mini-bar{height:4px;border-radius:999px;background:#e5eaed}
.rider-mini-step small{font-size:.66rem;color:var(--muted);font-weight:600}
.rider-mini-step.is-done .rider-mini-bar{background:#0d7480}
.rider-mini-step.is-done small{color:#1f3038}
.rider-mini-step.is-current .rider-mini-bar{background:#0d7480}
.rider-mini-step.is-current small{color:#0d7480;font-weight:700}
.rider-meta{display:flex;flex-wrap:wrap;gap:.4rem}
.rider-meta-chip{padding:.3rem .65rem;border-radius:8px;background:#f7f9fa;border:1px solid var(--border);font-size:.78rem;color:#1f3038;font-variant-numeric:tabular-nums}
.rider-meta-chip--cod{background:#fffbeb;border-color:#fde68a;color:#92400e;font-weight:700}
.rider-meta-chip--paid{background:#ecfdf5;border-color:#a7f3d0;color:#065f46;font-weight:700}
.rider-meta-chip--total{background:#ecf0f2;color:#1f3038;font-weight:700}
.rider-next-box{display:flex;align-items:center;justify-content:space-between;flex-wrap:wrap;gap:.35rem;padding:.6rem .75rem;border-radius:10px;background:#f7f9fa;border:1px solid var(--border)}
.rider-next-label{font-size:.8rem;font-weight:700;color:#0d7480}
.rider-actions{display:flex;flex-wrap:wrap;gap:.5rem;margin-top:.1rem}
.rider-actions button{flex:1 1 auto;border-radius:999px;min-height:48px}
.rider-open-btn{background:#fff;border:1px solid rgba(31,48,56,.25);color:#1f3038}
.rider-order-shell{display:grid;gap:.85rem}
.rider-back-btn{justify-self:start;padding-inline:.2rem;color:#0d7480;font-weight:700}
.rider-order-summary{display:grid;gap:.65rem}
.rider-order-title{margin:0;font-size:1.35rem;line-height:1.22}
.rider-summary-actions{display:grid}
.rider-op-panel{display:grid;gap:.85rem}
.rider-op-card{display:grid;gap:.7rem;padding:.95rem;border-radius:12px;background:#f7f9fa;border:1px solid var(--border)}
.rider-op-card--alert{background:#fffbeb;border-color:#fde68a}
.rider-op-banner{display:grid}
.rider-op-banner button{width:100%;border-radius:999px;min-height:48px}
.rider-op-list{display:grid;gap:.8rem}
.rider-reconcile-head{display:grid;gap:.4rem}
.rider-reconcile-head strong{font-size:.92rem;color:#1f3038}
.rider-progress{height:8px;border-radius:999px;background:#e5eaed;overflow:hidden}
.rider-progress__bar{display:block;height:100%;border-radius:999px;background:#0d7480;transition:width .2s ease}
.rider-reconcile-hint{margin:0;font-size:.82rem}
.rider-purchase-card{display:grid;gap:.65rem;padding:.95rem;border-radius:12px;background:#f7f9fa;border:1px solid var(--border)}
.rider-purchase-card.is-recorded{background:#f0fdf4;border-color:#a7f3d0}
.rider-purchase-card.is-pending{background:#fffbeb;border-color:#fde68a}
.rider-purchase-card.is-unavailable{background:#fef2f2;border-color:#fecaca}
.rider-purchase-card button{border-radius:999px}
.rider-quick-row,.rider-chat-chips{display:flex;flex-wrap:wrap;gap:.4rem;margin-top:.2rem}
.rider-chat-chips{margin-bottom:.6rem}
.rider-chip-btn{min-height:44px;padding:.35rem .8rem;border-radius:999px;border:1px solid var(--border);background:#fff;color:#1f3038;font-size:.78rem;font-weight:600}
.rider-gps-panel{display:grid;gap:.65rem}
.rider-gps-controls{display:grid;gap:.65rem}
.rider-gps-toggle{width:100%;min-height:48px;border-radius:999px}
.rider-gps-toggle.is-live{background:#e5f3f5;border-color:#0d7480;color:#0d7480}
.rider-disclosure{display:grid;gap:.65rem}
.rider-disclosure summary{min-height:44px;display:flex;align-items:center;justify-content:space-between;font-weight:650;color:#1f3038}
.vendor-m-page{display:grid;gap:1rem;padding-bottom:1.5rem}
.vendor-add-cta{min-height:44px;padding:0 .95rem;border-radius:999px;font-weight:650;white-space:nowrap}
.vendor-m-chat{display:grid;gap:.85rem}
.vendor-m-section{display:grid;gap:.75rem;background:#fff;border:1px solid var(--border);border-radius:16px;padding:1rem;box-shadow:0 4px 16px rgba(31,48,56,.04)}
.vendor-m-grid{display:grid;gap:.75rem;grid-template-columns:repeat(auto-fill,minmax(min(100%,15rem),1fr))}
.vendor-m-card{margin:0;display:grid;gap:.65rem;background:#fff;border:1px solid var(--border);border-radius:16px;padding:1rem;box-shadow:0 4px 16px rgba(31,48,56,.04)}
.vendor-m-product{overflow:hidden;border-radius:16px;background:#fff;border:1px solid var(--border);box-shadow:0 4px 16px rgba(31,48,56,.04)}
.vendor-m-product .product-body{display:grid;gap:.65rem;padding:.9rem}
.vendor-m-price{font-variant-numeric:tabular-nums;font-weight:700;color:#0d7480;font-size:.98rem}
.vendor-m-inline{display:grid;gap:.5rem;padding-top:.45rem;border-top:1px dashed var(--border)}
.vendor-m-inline-row{display:flex;gap:.5rem;align-items:stretch}
.vendor-m-inline-row input{flex:1;min-width:0}
.vendor-m-inline-row button{flex:0 0 auto;min-height:48px;padding:0 1rem;border-radius:12px}
.vendor-m-editor{display:grid;gap:.7rem}
.vendor-m-confirm{display:grid;gap:.65rem;padding-top:.5rem;border-top:1px solid var(--border)}
"#,
    // Pure-Rust 3D Realistic Isometric Startup Splash Screen (Market Pickup -> Cruise -> Home Delivery)
    r#"
html:has(.splash-overlay),body:has(.splash-overlay){
  overflow:hidden;
}
.restore-quiet{
  min-height:100dvh;
  display:grid;
  place-items:center;
  padding:1.5rem;
  color:var(--muted);
  font-size:.9rem;
  font-weight:600;
}
.splash-overlay{
  position:fixed;
  inset:0;
  z-index:40;
  width:100%;
  height:100%;
  height:100dvh;
  overflow:hidden;
  background:#1d1924;
  display:grid;
  place-items:center;
  user-select:none;
  -webkit-user-select:none;
  opacity:1;
  transform:scale(1);
  transition:opacity .42s ease,transform .42s ease;
}
.splash-overlay.splash--exit{
  opacity:0;
  transform:scale(1.025);
  pointer-events:none;
}
.splash-svg{
  position:absolute;
  inset:0;
  width:100%;
  height:100%;
  display:block;
}
@media(min-width:540px){
  .splash-svg{
    width:min(100vw,480px);
    left:50%;
    transform:translateX(-50%);
    -webkit-mask-image:linear-gradient(90deg,transparent,black 10%,black 90%,transparent);
    mask-image:linear-gradient(90deg,transparent,black 10%,black 90%,transparent);
  }
}
.splash-camera{
  transform-box:view-box;
  transform-origin:196px 378px;
  animation:splash-camera-dive .92s cubic-bezier(.22,1,.36,1) both;
  will-change:transform,opacity;
}
.splash-world-scroll{
  transform:translate3d(0,0,0);
  will-change:transform;
}
.splash--zoom .splash-world-scroll{
  animation:splash-arrive-market 1.12s cubic-bezier(.22,1,.36,1) both;
}
:is(.splash--cruise,.splash--delivered,.splash--exit) .splash-world-scroll{
  animation:splash-deliver-ride 2.08s cubic-bezier(.34,0,.2,1) both;
}
.splash-headlight-beam{
  opacity:.78;
  mix-blend-mode:screen;
  transform-box:fill-box;
  transform-origin:left top;
  transition:opacity .45s ease,transform .45s ease;
}
.splash--reveal .splash-headlight-beam{
  opacity:.52;
}
.splash--cruise .splash-headlight-beam{
  opacity:1;
  animation:splash-headlight-pulse .52s ease-in-out infinite;
}
:is(.splash--delivered,.splash--exit) .splash-headlight-beam{
  opacity:.52;
}
.splash-brake-glow{
  opacity:.32;
  transform-box:fill-box;
  transform-origin:center;
  transition:opacity .32s ease,transform .32s ease;
}
.splash--reveal .splash-brake-glow{
  opacity:.82;
  transform:scale(1.18);
}
.splash--cruise .splash-brake-glow{
  opacity:.24;
  transform:scale(.85);
}
:is(.splash--delivered,.splash--exit) .splash-brake-glow{
  opacity:1;
  transform:scale(1.38);
}
.splash-rider{
  opacity:1;
  transform:translate(0,0) scale(1);
  transform-box:fill-box;
  transform-origin:center;
  transition:opacity .28s ease,transform .34s cubic-bezier(.22,1,.36,1);
}
.splash--reveal .splash-rider{
  animation:splash-rider-market-seat 2.08s ease both;
}
.splash--cruise .splash-rider{
  opacity:1;
  transform:translate(0,0) scale(1);
}
:is(.splash--delivered,.splash--exit) .splash-rider{
  opacity:0;
  transform:translate(18px,-12px) scale(.94);
  transition:opacity .26s ease,transform .32s cubic-bezier(.22,1,.36,1);
}
.splash-market-glow{
  opacity:0;
}
.splash--reveal .splash-market-glow{
  animation:splash-market-door-glow 2.08s ease both;
}
.splash-market-rider-in,.splash-market-rider-out{
  opacity:0;
  transform-box:fill-box;
  transform-origin:center bottom;
  pointer-events:none;
}
.splash--reveal .splash-market-rider-in{
  animation:splash-market-walk-in 2.08s ease-in-out both;
}
.splash--reveal .splash-market-rider-out{
  animation:splash-market-walk-out 2.08s ease-in-out both;
}
.splash-scooter-bob{
  transform:translateY(0);
  will-change:transform;
}
.splash-scooter-shadow,.splash-scooter-cast-shadow{
  transform-box:fill-box;
  transform-origin:center;
  transform:scale(1);
}
:is(.splash--zoom,.splash--cruise) .splash-scooter-bob{
  animation:splash-scooter-bob .52s ease-in-out infinite;
}
:is(.splash--zoom,.splash--cruise) .splash-scooter-shadow{
  animation:splash-shadow-bob .52s ease-in-out infinite;
}
.splash-route-arrow{
  opacity:0;
  transform:translate(-14px,-8px) scale(.86);
  transform-box:fill-box;
  transform-origin:center;
  transition:opacity .35s ease,transform .4s cubic-bezier(.22,1,.36,1);
}
.splash--cruise .splash-route-arrow{
  opacity:1;
  transform:translate(0,0) scale(1);
  animation:splash-arrow-pulse .95s ease-in-out infinite .28s;
}
:is(.splash--delivered,.splash--exit) .splash-route-arrow{
  opacity:0;
  transform:translate(10px,6px) scale(.9);
}
.splash-home-glow{
  opacity:0;
  transition:opacity .48s ease;
}
:is(.splash--delivered,.splash--exit) .splash-home-glow{
  opacity:1;
}
.splash-customer-out{
  opacity:0;
  transform:translate(11px,-11px) scale(.86);
  transform-box:fill-box;
  transform-origin:center bottom;
  transition:opacity .38s ease .14s,transform .62s cubic-bezier(.22,1,.36,1) .14s;
}
:is(.splash--delivered,.splash--exit) .splash-customer-out{
  opacity:1;
  transform:translate(0,0) scale(1);
}
.splash-rider-dismount{
  opacity:0;
  transform:translate(-26px,16px) scale(.92);
  transform-box:fill-box;
  transform-origin:center bottom;
  transition:opacity .28s ease .1s,transform .58s cubic-bezier(.22,1,.36,1) .1s;
}
:is(.splash--delivered,.splash--exit) .splash-rider-dismount{
  opacity:1;
  transform:translate(0,0) scale(1);
}
.splash-delivery-bag{
  opacity:0;
  transform:translate(-24px,13px) scale(.78);
  transform-box:fill-box;
  transform-origin:center;
  transition:opacity .3s ease .26s,transform .56s cubic-bezier(.22,1.18,.36,1) .26s;
}
:is(.splash--delivered,.splash--exit) .splash-delivery-bag{
  opacity:1;
  transform:translate(0,0) scale(1);
}
.splash-delivered-pin{
  opacity:0;
  transform:translateY(14px) scale(.35);
  transform-box:fill-box;
  transform-origin:center bottom;
  transition:opacity .32s ease .68s,transform .54s cubic-bezier(.34,1.56,.64,1) .68s;
}
:is(.splash--delivered,.splash--exit) .splash-delivered-pin{
  opacity:1;
  transform:translateY(0) scale(1);
}
.splash--delivered .splash-delivered-halo{
  transform-box:fill-box;
  transform-origin:center;
  animation:splash-pin-halo 1.2s ease-out infinite .55s;
}
.splash-brand-veil{
  position:absolute;
  left:0;
  right:0;
  bottom:0;
  height:clamp(12.5rem,38%,21rem);
  display:flex;
  flex-direction:column;
  align-items:center;
  justify-content:flex-end;
  gap:clamp(.5rem,1.8vh,1rem);
  padding:clamp(2.2rem,5vh,4rem) 1.25rem max(1.15rem,env(safe-area-inset-bottom));
  background:linear-gradient(
    to top,
    rgba(22,17,28,.98) 0%,
    rgba(25,20,32,.95) 54%,
    rgba(28,22,36,.78) 74%,
    rgba(28,22,36,.32) 89%,
    rgba(28,22,36,0) 100%
  );
  opacity:0;
  transform:translateY(26px);
  transition:opacity .52s ease,transform .6s cubic-bezier(.22,1,.36,1);
  pointer-events:none;
}
:is(.splash--reveal,.splash--cruise,.splash--delivered,.splash--exit) .splash-brand-veil{
  opacity:1;
  transform:translateY(0);
}
.splash-brand-lockup{
  display:flex;
  flex-direction:column;
  align-items:center;
  text-align:center;
  gap:.22rem;
}
.splash-brand-icon-wrap{
  width:3.55rem;
  height:3.55rem;
  border-radius:1.05rem;
  background:rgba(255,250,242,.95);
  box-shadow:0 10px 26px rgba(0,0,0,.42),0 0 0 1px rgba(255,232,179,.32);
  display:grid;
  place-items:center;
  margin-bottom:.25rem;
  opacity:0;
  transform:translateY(12px) scale(.92);
  transition:opacity .44s ease .1s,transform .5s cubic-bezier(.22,1,.36,1) .1s;
}
.splash-brand-icon{
  width:2.75rem;
  height:2.75rem;
  object-fit:contain;
}
.splash-wordmark{
  margin:0;
  font-family:Inter,ui-sans-serif,system-ui,-apple-system,sans-serif;
  font-size:clamp(2.1rem,8vw,2.65rem);
  font-weight:800;
  letter-spacing:-.045em;
  line-height:1;
  color:#fff8ee;
  text-shadow:0 4px 18px rgba(0,0,0,.45);
  opacity:0;
  transform:translateY(14px);
  transition:opacity .44s ease .18s,transform .52s cubic-bezier(.22,1,.36,1) .18s;
}
.splash-wordmark-dot{
  color:#3fd092;
}
.splash-subtitle{
  margin:.2rem 0 0;
  font-size:.72rem;
  font-weight:750;
  letter-spacing:.28em;
  color:#f5cb78;
  text-indent:.28em;
  opacity:0;
  transform:translateY(10px);
  transition:opacity .42s ease .28s,transform .48s cubic-bezier(.22,1,.36,1) .28s;
}
.splash-tagline{
  margin:.55rem 0 0;
  font-size:.74rem;
  font-weight:600;
  letter-spacing:.03em;
  color:rgba(245,236,225,.78);
  opacity:0;
  transform:translateY(8px);
  transition:opacity .42s ease .38s,transform .48s ease .38s,color .25s ease;
}
.splash--delivered .splash-tagline{
  color:#58e0a4;
  font-weight:700;
}
:is(.splash--reveal,.splash--cruise,.splash--delivered,.splash--exit) :is(.splash-brand-icon-wrap,.splash-wordmark,.splash-subtitle,.splash-tagline){
  opacity:1;
  transform:translateY(0) scale(1);
}
@keyframes splash-camera-dive{
  0%{transform:scale(.68) translate(10px,24px);opacity:.85}
  22%{opacity:1}
  100%{transform:scale(1.26) translate(-6px,-18px);opacity:1}
}
@keyframes splash-arrive-market{
  0%{transform:translate3d(var(--splash-arrive-dx),var(--splash-arrive-dy),0)}
  100%{transform:translate3d(0,0,0)}
}
@keyframes splash-rider-market-seat{
  0%{opacity:1;transform:translate(0,0) scale(1)}
  10%{opacity:0;transform:translate(16px,-10px) scale(.94)}
  87%{opacity:0;transform:translate(14px,-9px) scale(.94)}
  100%{opacity:1;transform:translate(0,0) scale(1)}
}
@keyframes splash-market-door-glow{
  0%,28%{opacity:0}
  44%,68%{opacity:.95}
  88%,100%{opacity:0}
}
@keyframes splash-market-walk-in{
  0%,6%{opacity:0;transform:translate(-52px,17px) scale(.95)}
  14%{opacity:1;transform:translate(-44px,14px) scale(1)}
  40%{opacity:1;transform:translate(0,0) scale(.94)}
  49%{opacity:0;transform:translate(10px,-8px) scale(.84)}
  100%{opacity:0;transform:translate(10px,-8px) scale(.84)}
}
@keyframes splash-market-walk-out{
  0%,50%{opacity:0;transform:translate(10px,-8px) scale(.84)}
  60%{opacity:1;transform:translate(0,0) scale(.94)}
  86%{opacity:1;transform:translate(-44px,14px) scale(1)}
  95%,100%{opacity:0;transform:translate(-54px,18px) scale(.94)}
}
@keyframes splash-deliver-ride{
  0%{transform:translate3d(0,0,0)}
  100%{transform:translate3d(var(--splash-travel-dx),var(--splash-travel-dy),0)}
}
@keyframes splash-scooter-bob{
  0%,100%{transform:translateY(0)}
  50%{transform:translateY(-2.4px)}
}
@keyframes splash-headlight-pulse{
  0%,100%{opacity:1;transform:translateY(0)}
  50%{opacity:.9;transform:translateY(-2.0px)}
}
@keyframes splash-shadow-bob{
  0%,100%{transform:scale(1);opacity:.72}
  50%{transform:scale(.95);opacity:.58}
}
@keyframes splash-arrow-pulse{
  0%,100%{transform:translate(0,0) scale(1);opacity:.94}
  50%{transform:translate(7px,4px) scale(1.06);opacity:1}
}
@keyframes splash-pin-halo{
  0%{transform:scale(.9);opacity:.32}
  100%{transform:scale(1.48);opacity:0}
}
@media(prefers-reduced-motion:reduce){
  .splash-camera,.splash-world-scroll,.splash-rider,.splash-market-glow,.splash-market-rider-in,.splash-market-rider-out,.splash-scooter-bob,.splash-headlight-beam,.splash-scooter-shadow,.splash-route-arrow,.splash-delivered-halo{
    animation:none!important;
  }
  .splash-camera{
    opacity:1!important;
    transform:scale(1.26) translate(-6px,-18px)!important;
  }
  .splash-world-scroll{
    transform:translate3d(var(--splash-travel-dx),var(--splash-travel-dy),0)!important;
  }
  .splash-rider{
    opacity:0!important;
  }
  .splash-customer-out,.splash-rider-dismount,.splash-home-glow,.splash-delivery-bag,.splash-delivered-pin,.splash-brand-veil,.splash-brand-icon-wrap,.splash-wordmark,.splash-subtitle,.splash-tagline{
    opacity:1!important;
    transform:none!important;
  }
}
"#,
);

/// Compatibility alias for modules referencing `MOBILE_CSS`.
#[allow(dead_code)]
pub const MOBILE_CSS: &str = STYLESHEET;
