/// Embedded mobile stylesheet compiled directly into the Rust binary.
pub const MOBILE_CSS: &str = r#"
:root{font-family:Inter,ui-sans-serif,system-ui,-apple-system,sans-serif;color:#30252a;background:#faf7f3;color-scheme:light;--green:#713f51;--muted:#80727a;--border:#eadfdd}
*{box-sizing:border-box}
body{margin:0;background:#faf7f3}
button,input,select,textarea{font:inherit}
button{min-height:44px;padding:.55rem .85rem;border:1px solid var(--border);border-radius:.7rem;background:#fff;color:var(--green);font-weight:650;cursor:pointer}
button:focus-visible,input:focus-visible,select:focus-visible,textarea:focus-visible{outline:3px solid #d9745e;outline-offset:2px}
button:disabled{opacity:.48;cursor:default}
button.primary{color:#fff;background:var(--green);border-color:var(--green)}
button.quiet{background:transparent;border-color:transparent}
header,nav{display:flex;align-items:center;background:#fff;position:sticky;z-index:1;padding:.65rem max(1rem,calc((100vw - 65rem)/2));gap:.5rem}
header{top:0;justify-content:space-between;background:#faf7f3;border:0;padding-top:max(.85rem,env(safe-area-inset-top));padding-bottom:.85rem}
nav{position:fixed;bottom:0;left:0;right:0;justify-content:center;background:#fffcfa;border:0;box-shadow:0 -8px 30px #50333b0c;padding-top:.5rem;padding-bottom:max(.65rem,env(safe-area-inset-bottom));gap:.2rem;z-index:4}
nav button{flex:1;border:0;background:transparent;white-space:nowrap;display:flex;flex-direction:column;align-items:center;justify-content:center;gap:.18rem;color:#998d90;font-size:.69rem;font-weight:700;min-height:3.6rem;padding:.25rem .1rem;border-radius:.75rem}
nav button[aria-current=page]{background:transparent;color:var(--green)}
nav svg{width:1.4rem;height:1.4rem;fill:none;stroke:currentColor;stroke-width:1.7;stroke-linecap:round;stroke-linejoin:round}
.brand{display:flex;align-items:center;gap:.55rem;color:var(--green)}
.brand-logo{display:block;width:4rem;height:4rem;object-fit:contain}
.brand small,.order-link small{display:block}
.brand small{font-size:.57rem;font-weight:700;letter-spacing:.15em;color:#9b7c82;margin-top:.2rem}
.basket-shortcut{background:#fff;border:1px solid #eddfdc;border-radius:2rem;font-size:.8rem;color:var(--green)}
.basket-shortcut svg{width:1.1rem;height:1.1rem;vertical-align:middle;fill:none;stroke:currentColor;stroke-width:1.7;stroke-linecap:round;stroke-linejoin:round}
.basket-shortcut b{display:inline-grid;place-items:center;background:#d77360;color:#fff;border-radius:50%;min-width:1.3rem;height:1.3rem;margin-left:.25rem;font-size:.7rem}
main{width:min(100%,67rem);margin:auto;padding:.35rem 1rem 7rem}
section{margin:0 0 1rem}
h1,h2,h3,p{margin:0 0 .7rem}
h1{font-size:clamp(1.75rem,6vw,2.65rem);line-height:1.04;letter-spacing:-.035em}
h2{font-size:1.25rem;line-height:1.15}
p{line-height:1.55}
small,.muted{color:var(--muted)}
.hero{min-height:16rem;padding:1.7rem;border-radius:1.4rem;background:linear-gradient(95deg,#41253c 0%,#63374cd9 54%,#63374c55 100%),var(--hero);background-size:cover;background-position:center;color:#fff;display:flex;flex-direction:column;justify-content:center;box-shadow:0 12px 28px #643d4517}
.hero h1{font-family:Georgia,serif;font-weight:500;letter-spacing:-.04em;font-size:clamp(2.45rem,6vw,4rem);max-width:9ch;line-height:1.02}
.hero p{font-size:.9rem;max-width:29ch;color:#fff8f3;margin-top:.2rem;margin-bottom:0}
.hero .eyebrow{font-family:inherit;font-size:.62rem;letter-spacing:.16em;color:#f1bcb1;margin-bottom:.7rem}
.hero-location{display:inline-block;margin-top:1rem;padding:.45rem .7rem;border:1px solid #ffffff55;border-radius:2rem;font-size:.72rem;font-weight:700;color:#fff}
.eyebrow{color:#b76256;font-weight:800;font-size:.62rem;letter-spacing:.16em;margin-bottom:.45rem}
.market{padding:.35rem .1rem}
.market-intro,.section-heading,.page-title{display:flex;align-items:end;justify-content:space-between;gap:.5rem}
.market-intro{margin:1.65rem 0 .9rem}
.market-intro h2,.page-title h1,.account-page h1{font-family:Georgia,serif;font-size:clamp(1.65rem,5vw,2.15rem);font-weight:500;letter-spacing:-.035em;margin:0}
.favorites-link{border:0;background:#f4e5e1;font-size:.75rem;white-space:nowrap;border-radius:2rem}
.search-row{display:flex;align-items:center;gap:.35rem;background:#fff;border:1px solid #ecdfdc;border-radius:.9rem;padding:.3rem .35rem .3rem .8rem;box-shadow:0 4px 16px #50333b08}
.search-icon{font-size:1.8rem;line-height:1;color:#a38e91}
.search-row input:not([type=checkbox]){border:0;outline:0;background:transparent;padding:.5rem .25rem;font-size:.86rem;min-width:0}
.filter-button{background:var(--green);border-color:var(--green);color:#fff;border-radius:.65rem;font-size:.75rem}
.section-heading{margin:1.6rem 0 .8rem;align-items:center}
.section-heading h3{font-size:1rem;margin:0;color:#33252b}
.section-heading>span{font-size:.72rem;color:#a18c8d}
.picks-heading{margin-top:1.8rem}
.refresh-link{font-size:.75rem;color:#aa655c}
.category-list{display:flex;gap:.65rem;overflow-x:auto;padding:.15rem 0 .4rem;scrollbar-width:thin}
.category{flex:0 0 5.3rem;display:flex;flex-direction:column;align-items:center;gap:.5rem;background:transparent;border:0;padding:.25rem;font-size:.69rem;line-height:1.2;color:#68575d}
.category-icon{display:grid;place-items:center;width:3.9rem;height:3.9rem;border-radius:1.15rem;background:#f2e5df;font-size:1.65rem}
.category:nth-child(3n) .category-icon{background:#f4e9d8}
.category:nth-child(3n+1) .category-icon{background:#f0e1e5}
.category.active .category-icon{outline:2px solid #bd786c;outline-offset:2px}
.category.active{color:var(--green)}
.line,.actions,.field-pair{display:flex;gap:.6rem;align-items:center;justify-content:space-between}
.actions{justify-content:flex-start;flex-wrap:wrap}
.line h1,.line h2{margin:0}
.heading{margin-bottom:.7rem}
.filters input{flex:1;min-width:0}
.filter-drawer{display:grid;gap:.7rem;grid-template-columns:repeat(2,minmax(0,1fr));margin:.7rem 0}
.product-grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(min(100%,11rem),1fr));gap:.8rem;margin-top:1rem}
.product-card{overflow:hidden;display:flex;flex-direction:column;border:0;border-radius:1rem;background:#fff;box-shadow:0 5px 20px #51333b0c}
.product-photo{height:10.5rem;position:relative;background:#f0e8e2}
.product-photo img{width:100%;height:100%;object-fit:cover}
.product-photo-placeholder{display:grid;width:100%;height:100%;place-items:center;padding:.75rem;color:var(--muted);font-size:.75rem;text-align:center;background:#f0e8e2}
.photo-chip{position:absolute;left:.5rem;bottom:.5rem;max-width:calc(100% - 1rem);padding:.2rem .55rem;border-radius:999px;background:#fffcfa;border:1px solid var(--border);color:#30252a;font-size:.68rem;font-weight:700}
.heart{position:absolute;top:.5rem;right:.5rem;min-width:44px;padding:0;font-size:1.35rem;border:0;border-radius:50%;box-shadow:0 3px 14px #3823311a;color:#a75d64}
.product-info{display:flex;flex-direction:column;flex:1;padding:.8rem}
.product-info small{color:#a17e79;font-size:.7rem}
.product-info .line{margin-top:auto;font-size:.77rem}
.product-info h3{margin:.15rem 0 .35rem;font-size:.95rem}
.product-info p{font-size:.86rem}
.product-info .primary{min-width:2.5rem;font-size:1.2rem;padding:.15rem}
.panel,.empty{background:#fff;border:1px solid #eee3df;border-radius:1rem;padding:1rem;box-shadow:0 6px 24px #51333b08}
.empty{margin-top:1rem}
.empty-icon{display:grid;place-items:center;width:4.2rem;height:4.2rem;border-radius:1.5rem;background:#f4e5e0;color:#b66d60;font-size:2rem;margin:0 auto 1rem}
.market-empty,.state-empty{text-align:center;padding:2.8rem 1.2rem}
.market-empty h3,.state-empty h2{font-size:1.05rem}
.market-empty p,.state-empty p{font-size:.85rem;color:#887a7d;max-width:26rem;margin:.4rem auto 1rem}
.panel .line,.basket-row{border-bottom:1px solid #e9ede8;padding:.48rem 0}
.basket-row .line,.panel .line:last-child{border:0}
.panel .order-link{width:100%;text-align:left;margin-top:.65rem;padding:.65rem}
.totals{color:var(--green);font-size:1.05rem}
form,fieldset,label{display:grid;gap:.55rem}
fieldset{min-inline-size:0;border:0;margin:0;padding:0}
form button{justify-self:start}
label{font-weight:620}
.check{display:flex;align-items:center}
input:not([type=checkbox]),select,textarea{width:100%;min-height:44px;padding:.58rem .65rem;border:1px solid #b9c6b8;border-radius:.6rem;background:#fff;color:#17251d}
textarea{min-height:5rem;resize:vertical}
.field-pair>*{min-width:0;flex:1}
.notice{background:#fff4d7;border:1px solid #ead6a1;border-radius:.7rem;padding:.7rem;margin:.6rem 0}
.global{display:flex;justify-content:space-between;align-items:center;gap:.7rem}
[role=alert]{color:#8f211c}
.badge{display:inline-block;border-radius:2rem;background:#e2f0e2;color:#20452f;padding:.35rem .65rem;margin:.2rem 0 .75rem}
.timeline{padding-left:1.4rem}
.timeline li{margin-bottom:.6rem}
.chat{max-height:19rem;overflow:auto;border-bottom:1px solid var(--border);margin-bottom:.7rem}
.chat article{background:#f2f7ef;padding:.65rem;border-radius:.6rem;margin:0 0 .45rem}
.chat small{margin-left:.5rem}
.chat article p{white-space:pre-wrap;overflow-wrap:anywhere;margin:.2rem 0 0}
.qr{display:block;width:min(15rem,100%);margin:1rem 0}
.editor{position:fixed;z-index:5;inset:4vh 1rem auto;width:min(36rem,calc(100% - 2rem));max-height:85vh;overflow:auto;margin:auto;color:inherit;box-shadow:0 12px 64px #17282344}
.editor input,.editor select{min-width:0}
summary{cursor:pointer;font-weight:700}
.panel article + article{margin-top:1rem}
.orders-page,.account-page{padding:.8rem .1rem}
.page-title{margin:.5rem 0 1rem}
.page-description{color:#887a7d;font-size:.86rem}
.order-search{margin:1.3rem 0 .5rem}
.order-tabs{display:flex;overflow-x:auto;gap:.4rem;padding:.5rem 0 1rem}
.order-tabs button{border:0;background:transparent;white-space:nowrap;font-size:.78rem;color:#897b7f}
.order-tabs button[aria-pressed=true]{background:var(--green);color:#fff;border-radius:2rem}
.order-cards{display:grid;gap:.65rem}
.order-link{display:flex;align-items:center;text-align:left;gap:.8rem;width:100%;border:0;background:#fff;padding:.9rem;border-radius:1rem;color:#382b31;box-shadow:0 5px 20px #51333b0c}
.order-mark,.menu-icon{display:grid;place-items:center;width:2.8rem;height:2.8rem;flex:none;border-radius:.85rem;background:#f4e5e0;color:#a35d59;font-size:1.25rem}
.order-copy{flex:1}
.order-copy small{display:block;text-transform:capitalize;margin-top:.2rem;font-size:.75rem}
.order-total{font-size:.8rem;white-space:nowrap}
.profile-card{display:flex;align-items:center;gap:1rem;margin:1.3rem 0;background:var(--green);border-radius:1.25rem;padding:1.3rem;color:#fff}
.profile-avatar{display:grid;place-items:center;width:4rem;height:4rem;flex:none;border-radius:1.1rem;background:#f3b5a4;color:var(--green);font-size:2rem}
.profile-avatar img{width:100%;height:100%;object-fit:cover;border-radius:inherit}
.profile-card h2{margin:0 0 .2rem;font-size:1.1rem}
.profile-card p{font-size:.8rem;margin:0;color:#f7e3e1;overflow-wrap:anywhere}
.profile-card small{display:block;margin-top:.35rem;color:#f1c1b4;text-transform:capitalize}
.avatar-upload{margin:-.5rem 0 1rem;color:var(--green);font-size:.8rem}
.avatar-upload input{font-size:.75rem}
.account-menu{background:#fff;border-radius:1rem;overflow:hidden}
.account-menu button{width:100%;border:0;border-bottom:1px solid #f5ece8;border-radius:0;display:flex;align-items:center;text-align:left;gap:.8rem;padding:1rem;color:#3c3034}
.account-menu button>span:nth-child(2){flex:1}
.account-menu small{display:block;margin-top:.2rem;font-size:.72rem}
.account-menu b{font-size:1.5rem;color:#b8a8a8}
.signout{margin-top:1rem;border:0;color:#ad5553;background:#f8e9e5;width:100%}
.auth-panel{max-width:32rem;margin:1.5rem auto;padding:1.5rem}
.auth-panel h1{font-family:Georgia,serif;font-weight:500}
.auth-panel form{margin-top:1.25rem}
.live-map{position:relative;height:300px;width:100%;border-radius:16px;overflow:hidden;background:#e7ede5;margin:.8rem 0;border:1px solid var(--border)}
.map-tiles{position:absolute;inset:0;pointer-events:none}
.map-tile{position:absolute;width:256px;height:256px;max-width:none;user-select:none;-webkit-user-drag:none;pointer-events:none}
.map-route-svg{position:absolute;left:50%;top:50%;width:1280px;height:768px;transform:translate(-50%,-50%);pointer-events:none;z-index:1}
.map-pin{position:absolute;width:18px;height:18px;border-radius:50%;border:3px solid #fff;box-shadow:0 2px 8px rgba(48,37,42,.35);transform:translate(-50%,-50%);z-index:2}
.map-attribution{position:absolute;left:.5rem;bottom:.5rem;z-index:3;padding:.2rem .4rem;border-radius:.35rem;background:rgba(255,255,255,.92);color:#3c4b53;font-size:.62rem;text-decoration:none}.map-controls{position:absolute;right:.65rem;bottom:.65rem;display:flex;gap:.35rem;z-index:3}
.map-ctrl-btn{min-width:44px;min-height:44px;padding:0 .65rem;border:1px solid var(--border);border-radius:.75rem;background:rgba(255,255,255,.94);color:var(--green);font-weight:700;box-shadow:0 3px 12px rgba(48,37,42,.16)}
.map-recenter{font-size:.78rem}
.map-legend{font-size:.82rem}
.review-form{border-top:1px solid #eee3df;padding:1rem 0}
.rating-stars,.review-tags{display:flex;gap:.4rem;flex-wrap:wrap;margin:.5rem 0}
.rating-stars .star{font-size:1.8rem;color:#c5b9b3;background:transparent;border:0;padding:.15rem}
.rating-stars .selected{color:#dd8c38}
.review-tags button[aria-pressed=true]{background:#dbeee5;color:#17694c}
.applicant dl{display:grid;grid-template-columns:auto minmax(0,1fr);gap:.45rem 1rem}
.applicant dt{color:#705d64}
.applicant dd{margin:0;overflow-wrap:anywhere}
.applicant-actions{display:flex;flex-wrap:wrap;gap:.5rem}
:is(.app-shell--rider,.app-shell--vendor){min-height:100svh;background:#f7f9fa;color:#1f3038;--green:#0d7480;--muted:#5d6b72;--border:rgba(31,48,56,.12)}
:is(.app-shell--rider,.app-shell--vendor) header{background:#f7f9fa;border-bottom:1px solid var(--border)}
:is(.app-shell--rider,.app-shell--vendor) .brand small{color:#5d6b72}
:is(.app-shell--rider,.app-shell--vendor) nav{background:#fff;border-top:1px solid var(--border);box-shadow:0 -8px 24px rgba(31,48,56,.06)}
:is(.app-shell--rider,.app-shell--vendor) nav button{color:#5d6b72}
:is(.app-shell--rider,.app-shell--vendor) nav button[aria-current=page]{color:#0d7480}
:is(.app-shell--rider,.app-shell--vendor) h1,:is(.app-shell--rider,.app-shell--vendor) h2,:is(.app-shell--rider,.app-shell--vendor) h3{font-family:inherit;letter-spacing:-.025em;color:#1f3038}
:is(.app-shell--rider,.app-shell--vendor) .panel,:is(.app-shell--rider,.app-shell--vendor) .empty{border-color:var(--border);border-radius:16px;box-shadow:0 4px 16px rgba(31,48,56,.04)}
:is(.app-shell--rider,.app-shell--vendor) input:not([type=checkbox]),:is(.app-shell--rider,.app-shell--vendor) select,:is(.app-shell--rider,.app-shell--vendor) textarea{min-height:48px;font-size:16px;border:1px solid rgba(31,48,56,.22);border-radius:10px;color:#1f3038;background:#fff}
:is(.app-shell--rider,.app-shell--vendor) button.primary{min-height:48px;background:#0d7480;border-color:#0d7480;color:#fff;border-radius:999px}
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
.rider-purchase-card{display:grid;gap:.65rem;padding:.95rem;border-radius:12px;background:#f7f9fa;border:1px solid var(--border)}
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
@media(max-width:410px){main{padding-inline:.75rem}nav{gap:.15rem;padding-inline:.4rem}nav button{font-size:.65rem;padding-inline:.35rem}.line{flex-wrap:wrap}.product-grid{grid-template-columns:repeat(2,minmax(0,1fr))}.product-photo{height:8rem}.hero{min-height:14rem}.market-intro h2{font-size:1.55rem}.order-total{font-size:.73rem}}
@media(prefers-reduced-motion:reduce){.rider-gps-dot.is-live{box-shadow:none}}
"#;
