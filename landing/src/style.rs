/// Renders the entire responsive CSS system in pure Rust (zero external CSS files).
/// Follows the dealt `tasteskill 2.5.1` design tokens: `cool-white-slate` + `Host Grotesk`.
pub fn render_css() -> &'static str {
    r#"
:root {
  --p-bg: #f7f9fa;
  --p-surface: #ecf0f2;
  --p-ink: #1f3038;
  --p-muted: #5d6b72;
  --p-accent: #0d7480;
  --p-accent-ink: #ffffff;
  --p-action: #0d7480;
  --p-action-ink: #ffffff;
  --p-inv-bg: #1f3038;
  --p-inv-surface: #2c3c44;
  --p-inv-ink: #f7f9fa;
  --p-inv-muted: #9ea7ab;
  --p-inv-accent: #f7f9fa;
  --p-inv-accent-ink: #1f3038;
  --p-inv-action: #f7f9fa;
  --p-inv-action-ink: #1f3038;

  --bg: var(--p-bg);
  --surface: var(--p-surface);
  --card: #ffffff;
  --ink: var(--p-ink);
  --muted: var(--p-muted);
  --accent: var(--p-accent);
  --accent-ink: var(--p-accent-ink);
  --action: var(--p-action);
  --action-ink: var(--p-action-ink);
  --line: color-mix(in oklab, var(--ink) 12%, transparent);
  --line-strong: color-mix(in oklab, var(--ink) 28%, transparent);

  --font-display: "Host Grotesk", system-ui, -apple-system, sans-serif;
  --font-text: "Host Grotesk", system-ui, -apple-system, sans-serif;
  --font-mono: "JetBrains Mono", ui-monospace, "SFMono-Regular", Menlo, Consolas, monospace;
  --display-weight: 500;
  --display-tracking: -0.035em;
  --display-tracking-xl: -0.04em;

  --s-1: 4px;
  --s-2: 8px;
  --s-3: 12px;
  --s-4: 16px;
  --s-5: 24px;
  --s-6: 32px;
  --s-7: 48px;
  --s-8: 64px;

  --nav: 72px;
  --padt: 112px;
  --padb: 64px;
  --gut: 80px;
  --container: 1280px;
  --gutter: 24px;
  --bar: 0px;

  --r-sm: 8px;
  --r-md: 12px;
  --r-lg: 20px;
  --r-btn: 9999px;

  --t-h1: clamp(40px, 3.048vw + 28.11px, 72px);
  --t-h2: clamp(30px, 1.714vw + 23.3px, 48px);
  --t-h3: 20px;
  --t-lead: clamp(17px, 0.286vw + 15.89px, 20px);
  --t-body: 16px;
  --t-small: 14px;
  --t-label: 13px;

  --ease: cubic-bezier(0.2, 0.8, 0.2, 1);
  --ease-enter: cubic-bezier(0.22, 1, 0.36, 1);
}

@media (max-width: 1023px) {
  :root { --gut: 48px; }
}
@media (max-width: 639px) {
  :root {
    --nav: 56px;
    --padt: 88px;
    --padb: 48px;
    --gut: 24px;
    --gutter: 12px;
    --bar: calc(64px + env(safe-area-inset-bottom));
  }
}

*, *::before, *::after { box-sizing: border-box; }
img, svg { max-width: 100%; }
html {
  margin: 0;
  scroll-padding-top: 0;
  scroll-behavior: auto;
  -webkit-font-smoothing: antialiased;
}
body {
  margin: 0;
  font-family: var(--font-text);
  font-size: var(--t-body);
  line-height: 1.55;
  color: var(--ink);
  background: var(--bg);
}

h1, h2, h3, h4 {
  margin: 0;
  font-family: var(--font-display);
  font-weight: var(--display-weight);
  letter-spacing: var(--display-tracking);
  line-height: 1.08;
  color: var(--ink);
}
h1 { font-size: var(--t-h1); line-height: 1.02; letter-spacing: var(--display-tracking-xl); text-wrap: balance; }
h2 { font-size: var(--t-h2); text-wrap: balance; }
h3 { font-size: var(--t-h3); line-height: 1.25; }
p { margin: 0; color: var(--ink); }
a { color: inherit; }
ul, dl { margin: 0; padding: 0; list-style: none; }

.muted { color: var(--muted); }
.t-lead { font-size: var(--t-lead); line-height: 1.5; }
.t-body { font-size: var(--t-body); line-height: 1.55; }
.t-small { font-size: var(--t-small); line-height: 1.45; }
.t-label { font-size: var(--t-label); font-weight: 500; line-height: 1.4; letter-spacing: 0.01em; }

.ground-surface {
  --bg: var(--p-surface);
  --surface: var(--p-bg);
  --card: #ffffff;
  background: var(--bg);
  color: var(--ink);
}

.ground-inverse {
  --bg: var(--p-inv-bg);
  --surface: var(--p-inv-surface);
  --card: var(--p-inv-surface);
  --ink: var(--p-inv-ink);
  --muted: var(--p-inv-muted);
  --accent: var(--p-inv-accent);
  --accent-ink: var(--p-inv-accent-ink);
  --action: var(--p-inv-action);
  --action-ink: var(--p-inv-action-ink);
  --line: color-mix(in oklab, var(--ink) 14%, transparent);
  --line-strong: color-mix(in oklab, var(--ink) 32%, transparent);
  background: var(--bg);
  color: var(--ink);
}

.bg-mist {
  background:
    radial-gradient(60% 55% at 12% 8%, rgba(13, 116, 128, 0.08), transparent 70%),
    radial-gradient(55% 50% at 88% 12%, rgba(201, 139, 44, 0.06), transparent 70%),
    var(--bg);
}

.wrap {
  width: min(100% - 2 * var(--gut), var(--container));
  margin-inline: auto;
}

.grid {
  display: grid;
  grid-template-columns: repeat(12, minmax(0, 1fr));
  column-gap: var(--gutter);
  row-gap: var(--s-5);
}
.grid > * { min-width: 0; grid-column: 1 / -1; }

@media (min-width: 1024px) {
  .span-2 { grid-column: auto / span 2; }
  .span-4 { grid-column: auto / span 4; }
  .span-5 { grid-column: auto / span 5; }
  .span-6 { grid-column: auto / span 6; }
  .start-7 { grid-column: 7 / span 6; }
}

/* Focus visibility */
:is(a, button, select, input, summary, [tabindex]):focus-visible {
  outline: 2px solid var(--action);
  outline-offset: 2px;
}

/* Skip link */
.skip-link {
  position: absolute;
  left: -9999px;
  top: 12px;
  z-index: 200;
  padding: 10px 16px;
  border-radius: var(--r-btn);
  background: var(--action);
  color: var(--action-ink);
  text-decoration: none;
  font-weight: 500;
}
.skip-link:focus { left: var(--gut); }

/* Arc brand mark */
.mark {
  display: inline-block;
  width: 0.85em;
  height: 0.85em;
  margin-right: 0.35em;
  vertical-align: -0.06em;
  background: currentColor;
  -webkit-mask: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24'%3E%3Cpath d='M2.5 21.5V12a9.5 9.5 0 0 1 19 0v9.5h-6V12a3.5 3.5 0 0 0-7 0v9.5z'/%3E%3C/svg%3E") center / contain no-repeat;
  mask: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24'%3E%3Cpath d='M2.5 21.5V12a9.5 9.5 0 0 1 19 0v9.5h-6V12a3.5 3.5 0 0 0-7 0v9.5z'/%3E%3C/svg%3E") center / contain no-repeat;
}

/* Buttons & Links */
.btn-row {
  display: flex;
  flex-wrap: wrap;
  gap: var(--s-3);
  align-items: center;
}
.btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 8px;
  height: 44px;
  padding: 0 24px;
  border-radius: var(--r-btn);
  border: 1px solid transparent;
  font: 500 var(--t-body)/1 var(--font-text);
  text-decoration: none;
  cursor: pointer;
  white-space: nowrap;
  transition: background-color 150ms var(--ease), border-color 150ms var(--ease), transform 90ms var(--ease);
}
.btn--primary {
  background: var(--action);
  color: var(--action-ink);
}
.btn--primary:hover {
  background: color-mix(in oklab, var(--action) 84%, var(--ink));
}
.btn--secondary {
  background: var(--bg);
  color: var(--ink);
  border-color: color-mix(in oklab, var(--ink) 55%, transparent);
}
.btn--secondary:hover {
  background: color-mix(in oklab, var(--bg) 92%, var(--ink));
  border-color: var(--ink);
}
.btn--xl {
  height: 56px;
  padding: 0 28px;
  font-size: var(--t-lead);
}
.btn--wide {
  width: 100%;
  justify-content: space-between;
}
@media (hover: hover) and (pointer: fine) {
  .btn:hover { transform: translateY(-1px); }
  .btn--xl:hover { transform: translateY(-2px); }
  .btn:active { transform: translateY(1px) scale(0.985); }
}
@media (max-width: 639px) {
  .hero .btn-row { width: 100%; }
  .hero .btn-row .btn { width: 100%; }
}

.m-arrow {
  width: 12px;
  height: 12px;
  flex: none;
  overflow: visible;
  fill: none;
  stroke: currentColor;
  stroke-width: 1.6;
  stroke-linecap: round;
  stroke-linejoin: round;
}
.m-arrow__stem {
  opacity: 0;
  transform: scaleX(0.2);
  transform-origin: 1px 50%;
  transition: opacity 150ms var(--ease), transform 150ms var(--ease);
}
.m-arrow__head { transition: transform 150ms var(--ease); }
:is(a, button):hover > .m-arrow .m-arrow__stem,
:is(a, button):focus-visible > .m-arrow .m-arrow__stem {
  opacity: 1;
  transform: none;
}
:is(a, button):hover > .m-arrow .m-arrow__head,
:is(a, button):focus-visible > .m-arrow .m-arrow__head {
  transform: translateX(3px);
}

.link {
  position: relative;
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font-weight: 500;
  text-decoration: none;
  padding-bottom: 2px;
  background-image: linear-gradient(currentColor, currentColor), linear-gradient(var(--line-strong), var(--line-strong));
  background-repeat: no-repeat;
  background-size: 0% 1px, 100% 1px;
  background-position: 0 100%, 0 100%;
  transition: background-size 150ms var(--ease);
}
.link:hover, .link:focus-visible { background-size: 100% 1px, 100% 1px; }

/* Fixed Header + Pure-CSS Desktop Dropdown & Mobile Drawer */
.nav {
  position: fixed;
  inset: 0 0 auto 0;
  z-index: 60;
  height: var(--nav);
  background: var(--bg);
  color: var(--ink);
  border-bottom: 1px solid var(--line);
}
.nav__bar {
  height: 100%;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--s-4);
}
.nav__actions {
  display: flex;
  align-items: center;
  gap: 10px;
}
.nav__actions .btn { padding: 0 18px; }
.nav-basket {
  position: relative;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 40px;
  height: 40px;
  border-radius: 999px;
  background: var(--accent);
  color: #fff;
  text-decoration: none;
  transition: transform .14s ease, background-color .16s ease;
}
.nav-basket:hover { transform: translateY(-1px); background: var(--accent-hover, #0d5c5c); }
.nav-basket:active { transform: translateY(0) scale(0.97); }
.nav-basket__badge {
  position: absolute;
  top: -4px;
  right: -4px;
  min-width: 18px;
  height: 18px;
  padding: 0 5px;
  border-radius: 999px;
  background: var(--ink);
  color: #fff;
  font-size: 11px;
  font-weight: 700;
  line-height: 18px;
  text-align: center;
  border: 2px solid var(--bg);
}
.nav-profile { position: relative; }
.nav-profile summary { list-style: none; }
.nav-profile summary::-webkit-details-marker { display: none; }
.nav-profile__trigger {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  height: 40px;
  padding: 0 12px 0 6px;
  border-radius: 999px;
  border: 1px solid var(--line-strong);
  background: var(--bg);
  color: var(--ink);
  font-size: 14px;
  font-weight: 500;
  cursor: pointer;
  transition: transform .14s ease, border-color .16s ease;
}
.nav-profile__trigger:hover { transform: translateY(-1px); border-color: var(--accent); }
.nav-profile__trigger .chev { transition: transform 150ms var(--ease); }
.nav-profile[open] .nav-profile__trigger .chev { transform: rotate(180deg); }
.nav-profile__avatar {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 28px;
  height: 28px;
  border-radius: 999px;
  background: #e6f4f1;
  color: var(--accent);
  font-size: 12px;
  font-weight: 700;
}
.nav-profile__name { max-width: 110px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.nav-profile__menu {
  position: absolute;
  right: 0;
  top: calc(100% + 8px);
  min-width: 220px;
  padding: 8px;
  border-radius: var(--r-md, 12px);
  border: 1px solid var(--line);
  background: var(--bg);
  box-shadow: 0 12px 28px rgba(15, 23, 42, 0.12);
  display: grid;
  gap: 2px;
  z-index: 40;
}
.nav-profile__head {
  display: grid;
  gap: 2px;
  padding: 8px 10px 10px;
  border-bottom: 1px solid var(--line);
  margin-bottom: 4px;
}
.nav-profile__head strong { font-size: 13.5px; color: var(--ink); }
.nav-profile__head span { font-size: 12px; color: var(--muted); overflow: hidden; text-overflow: ellipsis; }
.nav-profile__item,
.nav-profile__logout {
  display: flex;
  align-items: center;
  width: 100%;
  padding: 9px 10px;
  border-radius: var(--r-sm);
  border: 0;
  background: transparent;
  color: var(--ink);
  font-size: 13.5px;
  font-weight: 500;
  text-decoration: none;
  text-align: left;
  cursor: pointer;
}
.nav-profile__item:hover { background: var(--surface); }
.nav-profile__logout-form { margin-top: 4px; padding-top: 4px; border-top: 1px solid var(--line); }
.nav-profile__logout { color: #b91c1c; }
.nav-profile__logout:hover { background: #fef2f2; }
.nav__logo {
  display: inline-flex;
  align-items: center;
  font-family: var(--font-display);
  font-weight: 500;
  font-size: 20px;
  letter-spacing: -0.02em;
  text-decoration: none;
  white-space: nowrap;
}
.nav__links {
  display: flex;
  align-items: center;
  gap: var(--s-2);
  flex: 1;
}
.nav__item { position: static; }
.nav__link {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  padding: 8px 12px;
  font-size: 15px;
  font-weight: 500;
  text-decoration: none;
  color: var(--ink);
  white-space: nowrap;
}
.nav__link .chev { width: 12px; height: 12px; transition: transform 150ms var(--ease); }
.nav__item:is(:hover, :focus-within) .nav__link .chev { transform: rotate(180deg); }

.nav__menu {
  position: fixed;
  left: 0;
  right: 0;
  top: var(--nav);
  background: var(--bg);
  border-bottom: 1px solid var(--line);
  padding-block: var(--s-6);
  opacity: 0;
  visibility: hidden;
  pointer-events: none;
  transform: translateY(-6px);
  transition: opacity 150ms var(--ease), transform 150ms var(--ease), visibility 0s linear 150ms;
}
.nav__item:is(:hover, :focus-within) > .nav__menu {
  opacity: 1;
  visibility: visible;
  pointer-events: auto;
  transform: none;
  transition: opacity 200ms var(--ease) 100ms, transform 200ms var(--ease) 100ms, visibility 0s linear 100ms;
}

.menu-card {
  display: flex;
  flex-direction: column;
  gap: var(--s-2);
  text-decoration: none;
}
.menu-card .panel {
  height: 170px;
  border-radius: var(--r-md);
  overflow: hidden;
  background: var(--surface);
}
.menu-card .frame__img {
  width: 100%;
  height: 100%;
  object-fit: cover;
  display: block;
  transition: transform 600ms var(--ease);
}
.menu-card:hover .frame__img { transform: scale(1.03); }
.t-card { font-weight: 500; font-size: var(--t-body); color: var(--ink); }

.nav-check {
  position: absolute;
  opacity: 0;
  pointer-events: none;
}
.nav__toggle {
  display: none;
  width: 44px;
  height: 44px;
  border-radius: var(--r-btn);
  border: 1px solid var(--line-strong);
  background: var(--bg);
  color: var(--ink);
  align-items: center;
  justify-content: center;
  cursor: pointer;
}
.nav__drawer {
  display: none;
  position: fixed;
  inset: var(--nav) 0 0 0;
  z-index: 55;
  background: var(--bg);
  padding: var(--s-6) var(--gut);
  flex-direction: column;
  gap: var(--s-2);
  overflow-y: auto;
}
.nav__drawer a {
  display: flex;
  align-items: center;
  min-height: 56px;
  font-size: 20px;
  font-weight: 500;
  text-decoration: none;
  border-bottom: 1px solid var(--line);
}
.nav__drawer .btn {
  margin-top: var(--s-5);
  width: 100%;
  min-height: 48px;
  border-bottom: 0;
}

@media (max-width: 1023px) {
  .nav__links { display: none; }
  .nav__toggle { display: inline-flex; }
  .nav-check:checked ~ .nav__drawer { display: flex; }
}
@media (max-width: 639px) {
  .nav__actions { display: none; }
}

/* Sections: 1H or 2H screen rhythm */
main > section,
footer.closing {
  height: calc(var(--h, 1) * 100svh);
  padding-top: var(--padt);
  padding-bottom: calc(var(--padb) + var(--bar));
  position: relative;
}
main > section > .wrap,
footer.closing > .wrap {
  height: 100%;
  display: flex;
  flex-direction: column;
  position: relative;
  z-index: 1;
}

.section-head {
  max-width: 760px;
  margin-bottom: var(--s-6);
  display: grid;
  gap: var(--s-3);
}
.section-head--split {
  max-width: none;
  display: flex;
  align-items: flex-end;
  justify-content: space-between;
  gap: var(--s-5);
  flex-wrap: wrap;
}
.section-head--split > div {
  display: grid;
  gap: var(--s-3);
  max-width: 760px;
}

/* Hero (centred over live dispatch window) */
.hero--centred {
  height: 100svh;
  padding-top: calc(var(--nav) + var(--s-6));
  padding-bottom: var(--s-6);
}
.hero-text {
  height: 100%;
  display: flex;
  flex-direction: column;
}
.hero__c {
  display: grid;
  justify-items: center;
  text-align: center;
  gap: var(--s-4);
  max-width: 880px;
  margin-inline: auto;
}
.hero__c h1 { max-width: 16ch; }
.hero__lead { max-width: 52ch; color: var(--ink); font-size: var(--t-lead); line-height: 1.5; }
.hero__c .btn-row { justify-content: center; margin-top: var(--s-2); }

.pill {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  padding: 6px 14px;
  border-radius: 9999px;
  border: 1px solid var(--line);
  background: var(--card);
  font-size: var(--t-small);
  font-weight: 500;
  text-decoration: none;
}

.hero__window {
  flex: 1 1 0;
  min-height: clamp(210px, 32svh, 340px);
  margin-top: var(--s-6);
  border-radius: var(--r-lg);
  position: relative;
  overflow: hidden;
  -webkit-mask-image: linear-gradient(to bottom, #000 82%, transparent);
  mask-image: linear-gradient(to bottom, #000 82%, transparent);
  background:
    radial-gradient(120% 60% at 70% 118%, rgba(13, 116, 128, 0.22) 0 42%, transparent 43%),
    radial-gradient(90% 50% at 15% 108%, rgba(31, 48, 56, 0.14) 0 42%, transparent 43%),
    linear-gradient(180deg, #e5eef2 0%, #d2e0e6 100%);
}
.hero__window > .ly-piece {
  position: absolute;
  left: 50%;
  top: var(--s-5);
  width: min(880px, calc(100% - 2 * var(--s-5)));
  transform: translateX(-50%);
}

@keyframes suki-rise {
  from { opacity: 0; transform: translateY(12px); }
  to { opacity: 1; transform: none; }
}
.hero[data-enter] .hero__c { animation: suki-rise 560ms var(--ease-enter) both; }

/* Dark Dispatch Window inside Hero */
.d-win--dark {
  background: #141c20;
  color: #f0f4f5;
  border-radius: 14px;
  border: 1px solid rgba(255, 255, 255, 0.12);
  overflow: hidden;
  box-shadow: 0 24px 48px -24px rgba(15, 25, 30, 0.45);
}
.d-win__bar {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 9px 14px;
  border-bottom: 1px solid rgba(255, 255, 255, 0.08);
  font-size: 13px;
  color: #9ea7ab;
}
.d-win__bar b { color: #f7f9fa; font-weight: 500; }
.d-win__bar .sp { flex: 1; }
.d-win__dots { display: inline-flex; gap: 6px; }
.d-win__dots i { width: 8px; height: 8px; border-radius: 50%; background: rgba(255, 255, 255, 0.22); display: block; }
.d-win__body { display: grid; grid-template-columns: 270px 1fr; min-height: 194px; }
.inbox {
  border-right: 1px solid rgba(255, 255, 255, 0.08);
  padding: 8px 10px;
  display: grid;
  align-content: start;
  gap: 3px;
}
.inbox .q {
  height: 28px;
  margin-bottom: 3px;
  border-radius: 8px;
  background: rgba(255, 255, 255, 0.06);
  display: flex;
  align-items: center;
  padding: 0 10px;
  color: #9ea7ab;
  font-size: 13px;
}
.inbox .t {
  display: grid;
  grid-template-columns: 30px 1fr auto;
  gap: 1px 10px;
  padding: 5px 8px;
  border-radius: 8px;
  font-size: 13px;
}
.inbox .t.is-on { background: rgba(255, 255, 255, 0.08); }
.inbox .t i {
  grid-row: 1 / span 2;
  width: 30px;
  height: 30px;
  border-radius: 50%;
  display: grid;
  place-items: center;
  font: 500 12px/1 var(--font-text);
  font-style: normal;
  color: #141c20;
}
.inbox .t b { font-weight: 500; color: #f7f9fa; }
.inbox .t time { color: #9ea7ab; font-size: 13px; }
.inbox .t span { grid-column: 2 / -1; color: #9ea7ab; }
.convo { display: grid; min-width: 0; align-content: start; }
.d-chat { padding: 10px 14px; display: grid; gap: 6px; font-size: 13px; }
.d-msg { padding: 6px 10px; border-radius: 10px; line-height: 1.35; max-width: 88%; }
.d-msg--me { justify-self: end; background: #0d7480; color: #ffffff; }
.d-tool { font-size: 13px; color: #9ea7ab; padding-left: 2px; }
.d-msg--bot { background: #202b30; color: #f0f4f5; border: 1px solid rgba(255, 255, 255, 0.08); }
.d-msg--bot small { display: inline; margin-left: 8px; color: #9ea7ab; }
.acts { display: flex; gap: 8px; }
.acts span {
  height: 28px;
  padding: 0 12px;
  border-radius: 99px;
  display: inline-flex;
  align-items: center;
  font-size: 13px;
  font-weight: 500;
  background: #f7f9fa;
  color: #1f3038;
}
.acts span + span { background: rgba(255, 255, 255, 0.1); color: #f0f4f5; }

@media (max-width: 1180px), (max-height: 820px) {
  .inbox .t:nth-of-type(4) { display: none; }
}
@media (max-width: 639px) {
  .hero--centred { padding-top: calc(var(--nav) + var(--s-4)); padding-bottom: var(--s-4); }
  .hero__window {
    min-height: 215px;
    margin-top: var(--s-4);
    -webkit-mask-image: linear-gradient(to bottom, #000 calc(100% - 28px), transparent);
    mask-image: linear-gradient(to bottom, #000 calc(100% - 28px), transparent);
  }
  .hero__window > .ly-piece { left: var(--s-3); top: var(--s-3); width: calc(100% - 2 * var(--s-3)); transform: none; }
  .hero__window .d-win__bar .sp ~ span,
  .hero__window .d-tool,
  .hero__window .d-msg--bot small,
  .inbox { display: none; }
  .d-win__body { grid-template-columns: 1fr; min-height: 0; }
}

/* Cards & Market Hubs (#hubs) */
.card {
  display: flex;
  flex-direction: column;
  gap: var(--s-2);
}
.card--open .panel {
  margin-top: var(--s-4);
  border-radius: var(--r-lg);
  overflow: hidden;
  background: var(--surface);
}
#hubs .section-head { margin-bottom: var(--s-5); }
#hubs .panel { height: 340px; }
#hubs .panel .m-zoom { display: block; width: 100%; height: 100%; }
#hubs .panel .frame__img {
  width: 100%;
  height: 100%;
  object-fit: cover;
  display: block;
  transition: transform 600ms var(--ease);
}
@media (hover: hover) and (pointer: fine) {
  #hubs .card:hover .frame__img { transform: scale(1.03); }
}
@media (min-width: 640px) and (max-width: 1279px) {
  #price-index,
  #hubs {
    height: auto;
    min-height: 100svh;
  }
}
@media (min-width: 640px) and (max-width: 1023px) {
  #hubs .hub-cards { row-gap: var(--s-4); }
  #hubs .hub-cards > .card {
    display: grid;
    grid-template-columns: minmax(0, 5fr) minmax(0, 7fr);
    grid-auto-rows: min-content;
    column-gap: var(--s-5);
    align-content: start;
  }
  #hubs .hub-cards > .card > :not(.panel) { grid-column: 1; }
  #hubs .hub-cards > .card > .panel { grid-column: 2; grid-row: 1 / span 4; height: 148px; margin: 0; }
}
@media (max-width: 639px) {
  #hubs { --h: 2; }
  #hubs .panel { height: 168px; margin-top: var(--s-2); }
}

/* Daily Market Prices (#price-index) */
#price-index { --padt: 92px; --padb: 40px; }
#price-index .section-head { margin-bottom: var(--s-4); }
.price-row {
  display: grid;
  grid-template-columns: minmax(0, 2.2fr) minmax(0, 1fr) minmax(0, 0.9fr) auto;
  align-items: center;
  gap: var(--s-4);
  padding-block: 14px;
  border-bottom: 1px solid var(--line);
}
.price-row:last-child { border-bottom: 0; }
.price-row form { margin: 0; }
.price-row__item { display: flex; align-items: center; gap: var(--s-3); min-width: 0; }
.price-row__thumb { width: 48px; height: 48px; border-radius: var(--r-sm); object-fit: cover; flex: none; }
.price-row__name { display: block; font-weight: 500; font-size: var(--t-body); color: var(--ink); }
.price-row__origin { display: block; font-size: var(--t-small); color: var(--muted); }
.price-row__palengke { font-weight: 500; font-size: var(--t-body); color: var(--ink); font-variant-numeric: tabular-nums; white-space: nowrap; }
.price-row__palengke span { font-size: var(--t-small); color: var(--muted); }
.price-row__compare { display: grid; gap: 2px; font-size: var(--t-small); font-variant-numeric: tabular-nums; white-space: nowrap; }
.price-row__retail { color: var(--muted); text-decoration: line-through; }
.price-row__save { color: var(--accent); font-weight: 500; }

@media (min-width: 1024px) {
  .price-ledger {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    column-gap: var(--s-6);
  }
  .price-row {
    grid-template-columns: minmax(0, 1fr) auto auto;
    grid-template-rows: auto auto;
    gap: 2px var(--s-3);
    padding-block: 14px;
  }
  .price-row:nth-last-child(2):nth-child(odd),
  .price-row:last-child { border-bottom: 0; }
  .price-row__item { grid-column: 1; grid-row: 1 / span 2; }
  .price-row__palengke { grid-column: 2; grid-row: 1; text-align: right; }
  .price-row__compare { grid-column: 2; grid-row: 2; display: flex; justify-content: flex-end; gap: 8px; }
  .price-row form { grid-column: 3; grid-row: 1 / span 2; }
  .price-row .btn { padding: 0 16px; }
}
@media (min-width: 1024px) and (max-height: 820px) {
  :root { --padt: 88px; --padb: 28px; }
  .hero--centred { padding-top: calc(var(--nav) + var(--s-4)); padding-bottom: var(--s-4); }
  #hubs .section-head { margin-bottom: var(--s-3); }
  #hubs .panel { height: 220px; }
  #price-index .price-row { padding-block: 11px; }
  #calculator .section-head { margin-bottom: var(--s-3); }
  #calculator .quote-panel { padding: var(--s-4); gap: var(--s-3); }
  #calculator .quote-facts { margin-top: var(--s-4); padding-top: var(--s-3); }
  .delivery-frame { min-height: 420px; padding: var(--s-3); }
  .hub-map-img { max-height: 390px; }
  .phone-frame { min-height: 430px; padding: var(--s-4); }
  .device { gap: 10px; padding: 12px; }
  .device__card img { height: 58px; }
}

@media (min-width: 640px) and (max-width: 1023px) {
  .price-row { padding-block: 22px; }
}
@media (max-width: 639px) {
  #price-index { --padt: 64px; --padb: 12px; }
  #price-index .section-head { margin-bottom: var(--s-2); }
  #price-index .price-row:nth-child(n + 6) { display: none; }
  .price-row {
    grid-template-columns: 1fr auto;
    gap: 2px var(--s-3);
    padding-block: 5px;
  }
  .price-row__item { grid-column: 1 / -1; }
  .price-row__thumb { width: 38px; height: 38px; }
  .price-row__palengke { grid-column: 1; padding-left: 50px; }
  .price-row__compare { grid-column: 1; padding-left: 50px; display: grid; gap: 1px; }
  .price-row form { grid-column: 2; grid-row: 2 / span 2; }
}

/* Interactive Quote Calculator (#calculator, dark-band) */
.quote-split { align-items: start; }
.tabs { display: flex; flex-wrap: wrap; gap: var(--s-2); margin-top: var(--s-4); }
.tab {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-height: 44px;
  padding: 0 18px;
  border-radius: var(--r-btn);
  border: 1px solid var(--line-strong);
  background: transparent;
  color: var(--muted);
  font-size: var(--t-small);
  font-weight: 500;
  text-decoration: none;
  cursor: pointer;
}
.tab:hover { color: var(--ink); border-color: var(--ink); }
.tab[aria-selected="true"] {
  background: var(--ink);
  color: var(--bg);
  border-color: var(--ink);
}
.quote-facts {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: var(--s-4);
  margin-top: var(--s-5);
  padding-top: var(--s-4);
  border-top: 1px solid var(--line);
}
.quote-facts dt { font-size: var(--t-small); color: var(--muted); }
.quote-facts dd { margin: 4px 0 0; font-weight: 500; font-size: var(--t-body); font-variant-numeric: tabular-nums; }

.quote-panel {
  background: var(--surface);
  border: 1px solid var(--line);
  border-radius: var(--r-lg);
  padding: var(--s-5);
  display: grid;
  gap: var(--s-4);
}
.district-form {
  display: grid;
  gap: var(--s-2);
}
.district-form label { font-size: var(--t-small); font-weight: 500; color: var(--ink); }
.district-row {
  display: grid;
  grid-template-columns: 1fr auto;
  gap: var(--s-2);
}
.sim-select {
  width: 100%;
  min-height: 44px;
  padding: 0 var(--s-3);
  border-radius: var(--r-sm);
  border: 1px solid var(--line-strong);
  background: var(--bg);
  color: var(--ink);
  font: 400 var(--t-body)/1.3 var(--font-text);
}
.basket-list { display: grid; gap: var(--s-2); }
.basket-empty { padding: var(--s-4); border-radius: var(--r-sm); background: var(--bg); color: var(--muted); font-size: var(--t-small); }
.basket-item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--s-3);
  padding: var(--s-2) var(--s-3);
  border-radius: var(--r-sm);
  background: var(--bg);
  border: 1px solid var(--line);
}
.basket-item__left { display: flex; align-items: center; gap: var(--s-3); min-width: 0; }
.basket-item__thumb { width: 36px; height: 36px; border-radius: 6px; object-fit: cover; flex: none; }
.basket-item__info { min-width: 0; display: grid; gap: 2px; }
.basket-item__info strong { font-weight: 500; font-size: var(--t-small); color: var(--ink); }
.basket-item__meta { font-size: var(--t-label); color: var(--muted); }
.basket-item__controls { display: inline-flex; align-items: center; gap: 6px; flex: none; }
.basket-item__controls form { margin: 0; }
.qty-btn {
  width: 44px;
  height: 44px;
  border-radius: var(--r-sm);
  border: 1px solid var(--line-strong);
  background: var(--surface);
  color: var(--ink);
  font: 500 var(--t-body)/1 var(--font-text);
  cursor: pointer;
}
.qty-btn:hover { border-color: var(--ink); }
.qty-val {
  min-width: 48px;
  text-align: center;
  font-size: var(--t-small);
  font-variant-numeric: tabular-nums;
  color: var(--ink);
}
.quote-summary { display: grid; gap: var(--s-2); padding-top: var(--s-3); border-top: 1px solid var(--line); }
.quote-line { display: flex; justify-content: space-between; gap: var(--s-3); font-size: var(--t-small); color: var(--muted); font-variant-numeric: tabular-nums; }
.quote-line--total { padding-top: var(--s-2); border-top: 1px solid var(--line); font-size: var(--t-lead); font-weight: 500; color: var(--ink); }
.quote-line--save { color: var(--ink); font-weight: 500; }

@media (min-width: 640px) and (max-width: 1023px) {
  #calculator .section-head { margin-bottom: var(--s-3); }
  #calculator .grid { row-gap: var(--s-4); }
  #calculator .quote-facts { display: none; }
  #calculator .quote-panel { padding: var(--s-4); gap: var(--s-3); }
}
@media (max-width: 639px) {
  #calculator { --h: 2; }
  .quote-panel { padding: var(--s-3); }
  .district-row { grid-template-columns: 1fr; }
  .quote-facts { grid-template-columns: 1fr; }
}
@media (max-width: 479px) {
  .basket-item { flex-wrap: wrap; }
  .basket-item__thumb { width: 32px; height: 32px; }
  .basket-item__controls { width: 100%; justify-content: flex-end; }
}

/* Direct sourcing statement (#statement) */
#statement .t-label { color: var(--muted); margin-bottom: var(--s-5); }
.statement-text {
  font-family: var(--font-display);
  font-weight: var(--display-weight);
  letter-spacing: var(--display-tracking);
  font-size: clamp(28px, 2.8vw + 18px, 48px);
  line-height: 1.24;
  max-width: 30ch;
}
.statement-text strong { color: var(--accent); font-weight: 500; }
.statement-stats {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: var(--s-5);
  margin-top: var(--s-7);
  padding-top: var(--s-6);
  border-top: 1px solid var(--line);
}
.statement-stats dt { font-size: var(--t-small); color: var(--muted); }
.statement-stats dd { margin: 6px 0 6px; font-size: var(--t-lead); font-weight: 500; color: var(--ink); }
.closing .btn--xl { max-width: 100%; padding-inline: 20px; }
.sim-select { max-width: 100%; min-width: 0; }
.d-win__tool, code { overflow-wrap: anywhere; }
@media (min-width: 640px) and (max-width: 1023px) {
  .statement-stats > div {
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--r-md);
    padding: var(--s-5);
  }
  .statement-stats { margin-top: 96px; min-height: 300px; align-content: start; }
}
@media (max-width: 639px) {
  .statement-stats { grid-template-columns: 1fr; gap: var(--s-3); margin-top: var(--s-5); padding-top: var(--s-4); }
  .closing .btn--xl { width: 100%; height: 48px; font-size: var(--t-body); }
}

/* Cold-chain Delivery & Pure Rust Inline SVG Hub Diagram (#delivery) */
.delivery-points {
  display: grid;
  gap: var(--s-3);
  margin-top: var(--s-5);
  padding-top: var(--s-5);
  border-top: 1px solid var(--line);
}
.delivery-points div { display: flex; justify-content: space-between; gap: var(--s-4); font-size: var(--t-body); }
.delivery-points dt { color: var(--muted); }
.delivery-points dd { margin: 0; font-weight: 500; color: var(--ink); text-align: right; }

.delivery-frame {
  background: var(--card);
  border: 1px solid var(--line);
  border-radius: var(--r-lg);
  padding: var(--s-3);
  min-height: 500px;
  display: grid;
  place-items: center;
  overflow: hidden;
}
.hub-map-img {
  width: 100%;
  height: auto;
  max-height: 500px;
  display: block;
  border-radius: var(--r-md);
  object-fit: contain;
}
@media (min-width: 640px) and (max-width: 1023px) {
  #delivery .section-head { margin-bottom: var(--s-3); }
  #delivery .grid { row-gap: var(--s-4); }
  #delivery .delivery-points { margin-top: var(--s-3); padding-top: var(--s-3); gap: var(--s-2); }
  .delivery-frame { min-height: 480px; padding: var(--s-4); }
}
@media (max-width: 639px) {
  #delivery .section-head { margin-bottom: var(--s-3); }
  #delivery .grid { row-gap: var(--s-3); }
  #delivery .delivery-points { margin-top: var(--s-2); padding-top: var(--s-2); gap: 6px; }
  #delivery .delivery-points div:last-child { display: none; }
  .delivery-frame { min-height: 220px; padding: var(--s-3); }
}

/* Android Showcase (#app) */
.app-facts {
  display: grid;
  gap: var(--s-3);
  margin-top: var(--s-5);
  padding-top: var(--s-5);
  border-top: 1px solid var(--line);
}
.app-facts div { display: flex; justify-content: space-between; gap: var(--s-4); font-size: var(--t-body); }
.app-facts dt { color: var(--muted); }
.app-facts dd { margin: 0; font-weight: 500; color: var(--ink); text-align: right; }

.phone-frame {
  display: grid;
  place-items: center;
  background: var(--surface);
  border: 1px solid var(--line);
  border-radius: var(--r-lg);
  padding: var(--s-6);
  min-height: 580px;
}
.device {
  width: min(320px, 100%);
  background: var(--bg);
  border: 8px solid var(--ink);
  border-radius: 32px;
  padding: 14px;
  display: grid;
  gap: 12px;
}
.device__bar { display: flex; justify-content: space-between; align-items: center; font-size: 13px; color: var(--muted); }
.device__bar strong { color: var(--ink); font-weight: 500; }
.device__chips { display: flex; gap: 6px; flex-wrap: wrap; }
.device__chips span { font-size: 12px; padding: 4px 10px; border-radius: 99px; background: var(--surface); color: var(--ink); }
.device__chips span.is-on { background: var(--accent); color: var(--accent-ink); }
.device__grid { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 8px; }
.device__card { border: 1px solid var(--line); border-radius: 10px; overflow: hidden; background: var(--surface); }
.device__card img { width: 100%; height: 76px; object-fit: cover; display: block; }
.device__card div { padding: 6px 8px; display: grid; gap: 2px; font-size: 12px; }
.device__card strong { color: var(--ink); font-weight: 500; }
.device__card span { color: var(--accent); font-weight: 500; }
.device__foot { display: flex; justify-content: space-between; align-items: center; padding: 10px 12px; border-radius: 12px; background: var(--ink); color: var(--bg); font-size: 13px; }

@media (min-width: 640px) and (max-width: 1023px) {
  #app .section-head { margin-bottom: var(--s-3); }
  #app .grid { row-gap: var(--s-4); }
  #app .app-facts { margin-top: var(--s-3); padding-top: var(--s-3); gap: var(--s-2); }
  #app .btn-row { display: none; }
  .phone-frame { min-height: 460px; padding: var(--s-5); }
  .device { width: min(296px, 100%); padding: 10px; gap: 8px; }
  .device__card img { height: 56px; }
}
@media (max-width: 639px) {
  #app .section-head { margin-bottom: var(--s-3); }
  #app .app-facts, #app .btn-row { display: none; }
  .phone-frame { min-height: 0; padding: var(--s-3); margin-top: var(--s-2); }
  .device { width: 100%; padding: 10px; gap: 8px; border-width: 6px; border-radius: 24px; }
  .device__card img { height: 52px; }
}

/* Footer Closing */
footer.closing > .wrap {
  justify-content: space-between;
  gap: var(--s-7);
}
.closing__cta { display: grid; gap: var(--s-5); }
.closing__links {
  display: grid;
  gap: var(--s-6);
  padding-top: var(--s-6);
  border-top: 1px solid var(--line);
}
.footer__lede { color: var(--muted); max-width: 34ch; margin-top: var(--s-3); font-size: var(--t-small); }
.footer__col h3 { font-size: var(--t-label); color: var(--muted); margin-bottom: var(--s-3); font-weight: 500; }
.footer__col ul { display: grid; gap: 8px; }
.footer__col a { font-size: var(--t-small); text-decoration: none; color: var(--ink); }
.footer__col a:hover { text-decoration: underline; }
.footer__legal {
  display: flex;
  flex-wrap: wrap;
  justify-content: space-between;
  gap: var(--s-3);
  padding-top: var(--s-4);
  border-top: 1px solid var(--line);
  font-size: var(--t-label);
  color: var(--muted);
}
.footer__legal a { text-decoration: none; }

@media (max-width: 1023px) {
  footer.closing { height: auto; min-height: 100svh; }
  .closing__links .grid { grid-template-columns: repeat(2, minmax(0, 1fr)); }
  .closing__links .span-4 { grid-column: 1 / -1; }
}

/* Mobile Bottom Action Bar */
.actionbar {
  display: none;
}
@media (max-width: 639px) {
  .actionbar {
    position: fixed;
    inset: auto 0 0 0;
    z-index: 50;
    display: flex;
    padding: 8px var(--gut) calc(8px + env(safe-area-inset-bottom));
    background: var(--bg);
    border-top: 1px solid var(--line);
  }
  .actionbar .btn { width: 100%; height: 48px; }
}

/* Pure-Rust SSR Authentication Pages (/login, /register, /forgot-password, /reset-password, /account) */
.auth-section {
  height: auto;
  min-height: 100svh;
  display: flex;
  align-items: center;
  padding-top: calc(var(--nav) + var(--s-5));
  padding-bottom: var(--s-5);
}
.auth-split { align-items: center; }
.auth-intro { display: grid; gap: var(--s-3); align-content: start; justify-items: start; }
.auth-intro h1 { max-width: 14ch; font-size: clamp(34px, 2.3vw + 22px, 56px); }
.auth-lead { color: var(--muted); font-size: var(--t-lead); line-height: 1.5; max-width: 44ch; }
.auth-card {
  background: var(--card);
  border: 1px solid var(--line);
  border-radius: var(--r-lg);
  padding: var(--s-5);
  display: grid;
  gap: var(--s-3);
  box-shadow: 0 20px 44px -28px rgba(15, 25, 30, 0.25);
}
.auth-oauth-row {
  display: flex;
  justify-content: center;
  align-items: center;
}
.btn-oauth-circle {
  width: 48px;
  height: 48px;
  border-radius: 50%;
  background: #ffffff;
  border: 1px solid var(--line-strong);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  box-shadow: 0 6px 16px -6px rgba(15, 25, 30, 0.18);
  transition: transform 120ms var(--ease), border-color 150ms var(--ease), background-color 150ms var(--ease), box-shadow 150ms var(--ease);
}
.btn-oauth-circle:hover {
  transform: translateY(-1px);
  border-color: var(--ink);
  background: var(--surface);
  box-shadow: 0 10px 20px -8px rgba(15, 25, 30, 0.24);
}
.btn-oauth-circle:active { transform: translateY(1px) scale(0.97); }
.google-g { flex: none; display: block; width: 20px; height: 20px; }
.auth-divider {
  display: flex;
  align-items: center;
  gap: var(--s-3);
  font-size: var(--t-label);
  color: var(--muted);
}
.auth-divider::before, .auth-divider::after {
  content: "";
  flex: 1;
  height: 1px;
  background: var(--line);
}
.auth-form { display: grid; gap: var(--s-3); }
.auth-row-2 { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: var(--s-3); }
.auth-field { display: grid; gap: 5px; min-width: 0; }
.auth-label-row { display: flex; justify-content: space-between; align-items: baseline; gap: var(--s-2); }
.auth-label { font-size: var(--t-small); font-weight: 500; color: var(--ink); }
.auth-forgot { font-size: var(--t-small); color: var(--accent); text-decoration: none; font-weight: 500; }
.auth-forgot:hover { text-decoration: underline; }
.auth-input {
  width: 100%;
  min-width: 0;
  min-height: 48px;
  padding: 0 14px;
  border-radius: var(--r-sm);
  border: 1px solid var(--line-strong);
  background: var(--bg);
  color: var(--ink);
  font: 400 16px/1.3 var(--font-text);
}
.auth-input[aria-invalid="true"] { border-color: #b91c1c; background: #fef2f2; }
.field__error { margin: 0; font-size: var(--t-label); color: #b91c1c; font-weight: 500; }
.form__status {
  margin: 0;
  padding: 10px 14px;
  border-radius: var(--r-sm);
  font-size: var(--t-small);
  font-weight: 500;
}
.form__status.is-error { background: #fef2f2; border: 1px solid #fecaca; color: #991b1b; }
.form__status.is-ok { background: #f0fdfa; border: 1px solid #99f6e4; color: #0f766e; }
.auth-submit { width: 100%; height: 48px; margin-top: 2px; }
.auth-switch { font-size: var(--t-small); color: var(--muted); text-align: center; }
.auth-form:has(option[value="vendor"]:checked) .auth-field--shop .auth-label::after {
  content: " · required";
  color: var(--accent);
}
.account-summary { display: grid; gap: var(--s-4); }
.account-dl { display: grid; gap: var(--s-2); border-top: 1px solid var(--line); padding-top: var(--s-3); }
.account-dl div { display: flex; justify-content: space-between; gap: var(--s-3); font-size: var(--t-small); }
.account-dl dt { color: var(--muted); }
.account-dl dd { margin: 0; font-weight: 500; color: var(--ink); }
.auth-footer {
  border-top: 1px solid var(--line);
  padding-block: var(--s-4);
  font-size: var(--t-label);
  color: var(--muted);
  background: var(--bg);
}
.auth-footer__inner { display: flex; justify-content: space-between; flex-wrap: wrap; gap: var(--s-3); }
@media (max-width: 1023px) {
  .auth-intro { margin-bottom: var(--s-2); }
}
@media (max-width: 639px) {
  .auth-row-2 { grid-template-columns: 1fr; gap: 8px; }
  .auth-intro { margin-bottom: 0; gap: 6px; }
  .auth-intro .pill, .auth-lead { display: none; }
  .auth-card { padding: 12px 16px; gap: 8px; }
  .auth-form { gap: 8px; }
  .auth-field { gap: 3px; }
  .auth-input { min-height: 44px; }
  .auth-submit { height: 44px; }
  .btn-oauth-circle { width: 44px; height: 44px; }
  .auth-section { padding-top: calc(var(--nav) + 14px); padding-bottom: 14px; }
}

@media (prefers-reduced-motion: reduce) {
  .hero[data-enter] .hero__c { animation: none; }
  .hub-svg .svg-pulse { animation: none; }
  .btn, .menu-card .frame__img, #hubs .panel .frame__img, .m-arrow__stem, .m-arrow__head { transition: none; }
}

/* Pure-Rust Customer Portal (/customer) */
.customer-page main > section.cust-portal {
  height: auto;
  min-height: calc(100svh - 72px);
  padding-top: calc(var(--nav) + var(--s-4));
  padding-bottom: var(--s-6);
}
.customer-page main > section.cust-portal > .wrap {
  height: auto;
  display: block;
}
.cust-header {
  display: grid;
  gap: 6px;
  justify-items: start;
  margin-bottom: var(--s-4);
}
.cust-header h1 { margin: 4px 0 0; font-size: clamp(1.85rem, 3.6vw, 2.5rem); }
.cust-layout {
  display: grid;
  grid-template-columns: minmax(0, 1.8fr) minmax(320px, 1fr);
  gap: var(--s-4);
  align-items: start;
}
.cust-main { display: grid; gap: var(--s-4); min-width: 0; }
.cust-side { position: sticky; top: calc(var(--nav) + var(--s-3)); min-width: 0; }
.cust-card {
  background: var(--card);
  border: 1px solid var(--line);
  border-radius: var(--r-md);
  padding: var(--s-4);
  display: grid;
  gap: var(--s-3);
  box-shadow: 0 10px 30px rgba(31, 48, 56, .045);
}
.cust-card__head {
  display: flex;
  justify-content: space-between;
  align-items: flex-end;
  flex-wrap: wrap;
  gap: var(--s-3);
}
.cust-card__head h2 { margin: 4px 0 0; }
.cust-search { display: flex; gap: var(--s-2); align-items: center; flex: 1 1 320px; justify-content: flex-end; }
.cust-search .auth-input { min-height: 44px; flex: 1 1 240px; max-width: 340px; }
.cust-cats { display: flex; flex-wrap: wrap; gap: 8px; }
.cust-cat { text-decoration: none; cursor: pointer; }
.cust-cat.is-active { background: var(--accent); color: #fff; border-color: var(--accent); }
.cust-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(230px, 1fr));
  gap: var(--s-3);
}
.cust-product {
  border: 1px solid var(--line);
  border-radius: var(--r-sm);
  overflow: hidden;
  background: var(--bg);
  display: flex;
  flex-direction: column;
  transition: transform .18s ease, box-shadow .18s ease;
}
.cust-product:hover {
  transform: translateY(-2px);
  box-shadow: 0 12px 24px rgba(31, 48, 56, .08);
}
.cust-product__media { position: relative; }
.cust-product__link { display: block; height: 100%; }
.cust-chips {
  position: absolute;
  left: 8px;
  bottom: 8px;
  right: 8px;
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  pointer-events: none;
}
.cust-chip {
  display: inline-flex;
  align-items: center;
  padding: 3px 10px;
  border-radius: var(--r-btn);
  background: var(--card);
  border: 1px solid var(--line);
  color: var(--ink);
  font-size: var(--t-label);
  font-weight: 500;
  line-height: 1.4;
}
.cust-chip--inline { position: absolute; left: 12px; bottom: 12px; }
.cust-detail-page > .wrap { display: grid; gap: var(--s-5); }
.cust-detail-grid {
  display: grid;
  grid-template-columns: minmax(0, 1.2fr) minmax(0, 1fr);
  gap: var(--s-6);
  align-items: start;
}
.cust-gallery { display: grid; gap: var(--s-3); }
.cust-gallery__main {
  position: relative;
  border-radius: var(--r-lg);
  overflow: hidden;
  border: 1px solid var(--line);
  background: var(--surface);
}
.cust-gallery__main img { width: 100%; aspect-ratio: 4 / 3; object-fit: cover; display: block; }
.cust-gallery__no-photo { aspect-ratio: 4 / 3; }
.cust-thumbs { display: flex; flex-wrap: wrap; gap: var(--s-2); }
.cust-thumb {
  display: block;
  width: 72px;
  height: 56px;
  border-radius: var(--r-sm);
  overflow: hidden;
  border: 2px solid transparent;
}
.cust-thumb img { width: 100%; height: 100%; object-fit: cover; display: block; }
.cust-thumb.is-active { border-color: var(--accent); }
.cust-detail-info { display: grid; gap: var(--s-3); align-content: start; }
.cust-detail-price { font-size: 24px; margin: 0; }
.cust-detail-facts { display: flex; flex-wrap: wrap; gap: var(--s-2); }
@media (max-width: 859px) {
  .cust-detail-grid { grid-template-columns: 1fr; }
  .cust-thumb { width: 64px; height: 48px; }
}
.cust-product__media { height: 156px; background: var(--surface); overflow: hidden; }
.cust-product__no-photo,
.cust-gallery__no-photo {
  display: grid;
  width: 100%;
  min-height: 100%;
  place-items: center;
  padding: var(--s-3);
  color: var(--muted);
  background: var(--surface);
  font-size: var(--t-small);
  text-align: center;
}
.cust-product__media img {
  width: 100%;
  height: 100%;
  object-fit: cover;
  display: block;
  transition: transform .25s ease;
}
.cust-product:hover .cust-product__media img { transform: scale(1.03); }
.cust-product__body { padding: var(--s-3); display: flex; flex-direction: column; gap: 6px; flex: 1; }
.cust-product__body h3 { margin: 0; }
.cust-product__foot {
  margin-top: auto;
  padding-top: var(--s-2);
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 8px;
}
.cust-product__foot > div:first-child { display: grid; gap: 1px; white-space: nowrap; }
.cust-add-btn { min-height: 44px; padding-inline: 14px; white-space: nowrap; }
.cust-out { display: block; font-size: var(--t-label); color: #b91c1c; font-weight: 600; }
.cust-empty {
  grid-column: 1 / -1;
  padding: var(--s-4);
  border: 1px solid var(--line);
  border-radius: var(--r-sm);
  background: var(--surface);
  display: grid;
  gap: var(--s-2);
  justify-items: start;
}
.cust-basket__head h2 { margin: 4px 0 0; }
.cust-basket__empty { display: grid; gap: 6px; }
.cust-basket__rows { display: grid; gap: 10px; }
.cust-basket__row {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 10px;
  padding-bottom: 10px;
  border-bottom: 1px solid var(--line);
}
.cust-basket__info { display: grid; gap: 2px; min-width: 0; }
.cust-basket__qty { display: flex; gap: 4px; }
.cust-qty-btn {
  min-width: 40px;
  min-height: 40px;
  border-radius: var(--r-sm);
  border: 1px solid var(--line-strong);
  background: var(--bg);
  color: var(--ink);
  font-weight: 700;
  cursor: pointer;
  transition: transform .12s ease, border-color .16s ease, background-color .16s ease;
}
.cust-qty-btn:hover { transform: translateY(-1px); border-color: var(--accent); }
.cust-qty-btn:active { transform: translateY(0); }
.cust-basket__totals { display: grid; gap: 6px; padding-top: 4px; }
.cust-basket__totals > div { display: flex; justify-content: space-between; align-items: baseline; }
.cust-step-hint {
  display: grid;
  gap: 4px;
  padding: 12px 14px;
  border-radius: var(--r-sm);
  background: var(--surface);
  border: 1px solid var(--line);
}
.cust-step-hint strong { font-size: 13.5px; color: var(--ink); }
.cust-step-hint p { margin: 0; }
.cust-checkout-form { display: grid; gap: var(--s-3); }
.cust-clear-btn { width: 100%; }
.cust-addr-box {
  border-top: 1px solid var(--line);
  padding-top: var(--s-3);
}
.cust-addr-box summary {
  cursor: pointer;
  padding: 6px 0;
  transition: color .16s ease;
}
.cust-addr-box summary:hover { color: var(--accent); }
.cust-addr-box .auth-form { margin-top: var(--s-2); }
.cust-orders { display: grid; gap: 10px; }
.cust-order-empty {
  padding: 14px 16px;
  border-radius: var(--r-sm);
  background: var(--surface);
  border: 1px solid var(--line);
}
.cust-order {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: var(--s-3);
  padding: 12px 14px;
  border: 1px solid var(--line);
  border-radius: var(--r-sm);
  text-decoration: none;
  color: inherit;
  background: var(--bg);
  transition: transform .16s ease, border-color .16s ease;
}
.cust-order:hover { transform: translateY(-2px); border-color: var(--line-strong); }
.cust-order > div:first-child { display: grid; gap: 3px; min-width: 0; }
.cust-order__meta { display: flex; align-items: center; gap: 10px; flex: none; }
.cust-order.is-selected { border-color: var(--accent); background: #f0fdfa; }
.cust-detail {
  border-top: 1px solid var(--line);
  padding-top: var(--s-3);
  display: grid;
  gap: var(--s-2);
}
.cust-detail__head { display: flex; justify-content: space-between; align-items: center; }
.cust-detail__head h3 { margin: 0; }
.cust-detail__items { list-style: none; padding: 0; margin: 0; display: grid; gap: 6px; }
.cust-detail__items li { display: flex; justify-content: space-between; font-size: var(--t-small); }
.cust-detail__summary {
  display: flex;
  justify-content: space-between;
  flex-wrap: wrap;
  gap: 8px;
  padding-top: 8px;
  border-top: 1px solid var(--line);
  font-size: var(--t-small);
}
.cust-pay-form { display: grid; gap: 6px; margin-top: 8px; }
.cust-pay-row { display: flex; gap: 8px; }
.cust-pay-row .auth-input { min-height: 44px; flex: 1; }
.cust-drawer-out { width: 100%; justify-content: center; }
@media (max-width: 960px) {
  .cust-layout { grid-template-columns: 1fr; }
  .cust-side { position: static; }
  .cust-search { flex: 1 1 100%; justify-content: stretch; }
  .cust-search .auth-input { min-width: 0; max-width: none; }
}
/* Rider dispatch portal (tasteskill 2.5.1 cool-white-slate + Host Grotesk) */
.rider-page main > section.rider-shell {
  height: auto;
  min-height: calc(100svh - var(--nav));
  padding-top: calc(var(--nav) + var(--s-6));
  padding-bottom: var(--s-8);
}
.rider-page main > section.rider-shell > .wrap {
  height: auto;
  display: grid;
  gap: var(--s-5);
}
#queue, #workspace, #cod-handoff {
  scroll-margin-top: calc(var(--nav) + var(--s-4));
}
.rider-topbar {
  display: flex;
  flex-wrap: wrap;
  justify-content: space-between;
  align-items: flex-end;
  gap: var(--s-5);
  padding-bottom: var(--s-5);
  border-bottom: 1px solid var(--line);
}
.rider-topbar__head {
  display: grid;
  gap: var(--s-2);
  max-width: 700px;
}
.rider-eyebrow {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--s-2);
}
.rider-topbar__head h1 {
  font-size: clamp(30px, 2.2vw + 20px, 44px);
  line-height: 1.08;
  letter-spacing: var(--display-tracking);
  font-weight: var(--display-weight);
  margin: 2px 0 0;
}
.rider-lead {
  margin: 0;
  color: var(--ink);
  opacity: 0.86;
  line-height: 1.55;
  max-width: 62ch;
}
.rider-topbar__actions {
  display: flex;
  align-items: center;
  gap: var(--s-3);
  flex-wrap: wrap;
}
.rider-refresh { min-height: 44px; }
.rider-kpis {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: var(--s-4);
}
.rider-kpi {
  background: var(--card);
  border: 1px solid var(--line);
  border-radius: var(--r-lg);
  padding: var(--s-5);
  display: grid;
  gap: 6px;
}
.rider-kpi--alert {
  border-color: color-mix(in oklab, #b45309 32%, transparent);
  background: color-mix(in oklab, #fffbeb 65%, var(--card));
}
.rider-kpi strong {
  font-size: clamp(24px, 1.5vw + 16px, 32px);
  line-height: 1.08;
  letter-spacing: -0.025em;
  font-weight: 600;
  color: var(--ink);
  font-variant-numeric: tabular-nums;
  overflow-wrap: anywhere;
}
.rider-kpi span:last-child {
  font-size: var(--t-small);
  color: var(--muted);
}
.rider-filters {
  display: flex;
  flex-wrap: wrap;
  gap: var(--s-2);
}
.rider-filter {
  display: inline-flex;
  align-items: center;
  min-height: 44px;
  padding: 0 18px;
  border-radius: var(--r-btn);
  border: 1px solid var(--line);
  background: var(--card);
  color: var(--ink);
  text-decoration: none;
  font-size: var(--t-small);
  font-weight: 500;
  transition: transform .18s var(--ease), border-color .18s var(--ease), background-color .18s var(--ease);
}
.rider-filter:hover { transform: translateY(-2px); border-color: var(--line-strong); }
.rider-filter.is-active {
  background: var(--accent);
  border-color: var(--accent);
  color: var(--accent-ink);
}
.rider-layout {
  display: grid;
  grid-template-columns: minmax(0, 0.92fr) minmax(0, 1.28fr);
  gap: var(--s-5);
  align-items: start;
}
.rider-queue, .rider-workspace {
  background: var(--card);
  border: 1px solid var(--line);
  border-radius: var(--r-lg);
  padding: var(--s-6);
  display: grid;
  gap: var(--s-5);
  min-width: 0;
}
.rider-panel__head {
  display: flex;
  justify-content: space-between;
  align-items: flex-end;
  flex-wrap: wrap;
  gap: var(--s-3);
}
.rider-panel__head h2 {
  font-size: clamp(22px, 0.9vw + 18px, 28px);
  line-height: 1.15;
  letter-spacing: -0.025em;
  font-weight: var(--display-weight);
  margin: 4px 0 0;
}
.rider-panel__head h3 {
  margin: 0;
  font-size: 19px;
  line-height: 1.25;
}
.rider-queue__list { display: grid; gap: var(--s-3); }
.rider-empty-queue {
  padding: var(--s-5);
  border-radius: var(--r-md);
  border: 1px dashed var(--line-strong);
  background: var(--bg);
  display: grid;
  gap: 6px;
}
.rider-order-card {
  display: grid;
  gap: 10px;
  padding: var(--s-4);
  border: 1px solid var(--line);
  border-radius: var(--r-md);
  background: var(--bg);
  text-decoration: none;
  color: inherit;
  transition: transform .18s var(--ease), border-color .18s var(--ease), background-color .18s var(--ease);
}
.rider-order-card:hover { transform: translateY(-2px); border-color: var(--line-strong); }
.rider-order-card.is-selected {
  border-color: var(--accent);
  background: color-mix(in oklab, var(--accent) 6%, var(--card));
  box-shadow: inset 3px 0 0 var(--accent);
}
.rider-order-card__top {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 8px;
}
.rider-order-id {
  font-family: var(--font-mono);
  font-size: var(--t-label);
  font-weight: 500;
  color: var(--muted);
  letter-spacing: 0.01em;
}
.rider-order-card__addr {
  font-size: 16px;
  font-weight: 600;
  line-height: 1.35;
  color: var(--ink);
}
.rider-order-card__meta {
  display: flex;
  flex-wrap: wrap;
  gap: 6px 14px;
  font-size: var(--t-small);
  color: var(--muted);
  font-variant-numeric: tabular-nums;
}
.rider-order-card__total {
  color: var(--ink);
  font-weight: 600;
}
.rider-order-card__foot {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding-top: 8px;
  border-top: 1px solid var(--line);
}
.rider-next-hint {
  font-size: var(--t-label);
  font-weight: 500;
  color: var(--accent);
}
.rider-ws-head {
  display: flex;
  justify-content: space-between;
  align-items: flex-start;
  flex-wrap: wrap;
  gap: var(--s-3);
}
.rider-ws-head h2 {
  font-size: clamp(22px, 1vw + 18px, 30px);
  line-height: 1.15;
  letter-spacing: -0.025em;
  margin: 4px 0 0;
}
.rider-stepper {
  list-style: none;
  margin: 0;
  padding: var(--s-4);
  border-radius: var(--r-md);
  border: 1px solid var(--line);
  background: var(--bg);
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: var(--s-3);
}
.rider-step {
  display: flex;
  align-items: flex-start;
  gap: 10px;
  min-width: 0;
}
.rider-step__dot {
  flex: none;
  width: 28px;
  height: 28px;
  border-radius: 9999px;
  border: 1px solid var(--line-strong);
  background: var(--card);
  color: var(--muted);
  font-family: var(--font-mono);
  font-size: 13px;
  font-weight: 600;
  display: grid;
  place-items: center;
}
.rider-step__copy {
  display: grid;
  gap: 2px;
  min-width: 0;
}
.rider-step__copy strong {
  font-size: var(--t-small);
  font-weight: 600;
  color: var(--muted);
  line-height: 1.25;
}
.rider-step__copy span {
  font-size: var(--t-label);
  color: var(--muted);
  line-height: 1.3;
}
.rider-step.is-done .rider-step__dot {
  background: var(--accent);
  border-color: var(--accent);
  color: var(--accent-ink);
}
.rider-step.is-done .rider-step__copy strong {
  color: var(--ink);
}
.rider-step.is-current .rider-step__dot {
  border-color: var(--accent);
  background: color-mix(in oklab, var(--accent) 14%, var(--card));
  color: var(--accent);
}
.rider-step.is-current .rider-step__copy strong {
  color: var(--accent);
}
.rider-stepper-canceled {
  padding: 12px 16px;
  border-radius: var(--r-md);
  background: #fef2f2;
  border: 1px solid #fecaca;
  color: #991b1b;
  font-size: var(--t-small);
  font-weight: 500;
}
.rider-summary-grid {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: var(--s-3);
}
.rider-summary-cell {
  padding: 12px 14px;
  border-radius: var(--r-md);
  border: 1px solid var(--line);
  background: var(--bg);
  display: grid;
  gap: 3px;
  min-width: 0;
}
.rider-summary-cell strong {
  font-size: 17px;
  font-weight: 600;
  color: var(--ink);
  font-variant-numeric: tabular-nums;
}
.rider-summary-cell--accent {
  border-color: color-mix(in oklab, var(--accent) 30%, transparent);
  background: color-mix(in oklab, var(--accent) 6%, var(--card));
}
.rider-action-banner {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: var(--s-3);
  padding: var(--s-4);
  border-radius: var(--r-md);
  border: 1px solid color-mix(in oklab, var(--accent) 28%, transparent);
  background: color-mix(in oklab, var(--accent) 7%, var(--card));
}
.rider-action-banner--warn {
  border-color: color-mix(in oklab, #b45309 32%, transparent);
  background: #fffbeb;
}
.rider-action-banner__copy {
  display: grid;
  gap: 2px;
  flex: 1 1 240px;
}
.rider-action-banner__copy .t-label {
  color: var(--ink);
  font-weight: 600;
}
.rider-action-banner__copy p { margin: 0; }
.rider-map-section { display: grid; gap: var(--s-3); }
.rider-route-actions { display: flex; flex-wrap: wrap; gap: 10px; }
.rider-empty-hub { display: grid; gap: var(--s-4); }
.rider-map-frame {
  border-radius: var(--r-sm);
  overflow: hidden;
  border: 1px solid var(--line);
  background: var(--surface);
}
.rider-map-frame img {
  display: block;
  width: 100%;
  height: auto;
  max-height: 280px;
  object-fit: cover;
}
.rider-checklist {
  list-style: none;
  margin: 0;
  padding: 0;
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: var(--s-3);
}
.rider-checklist li {
  padding: var(--s-4);
  border-radius: var(--r-md);
  background: var(--bg);
  border: 1px solid var(--line);
  display: flex;
  align-items: flex-start;
  gap: 12px;
  font-size: var(--t-small);
}
.rider-checklist li > div { display: grid; gap: 4px; }
.rider-checklist__step {
  flex: none;
  width: 28px;
  height: 28px;
  border-radius: 9999px;
  background: color-mix(in oklab, var(--accent) 12%, var(--card));
  color: var(--accent);
  font-family: var(--font-mono);
  font-size: 13px;
  font-weight: 600;
  display: grid;
  place-items: center;
}
.rider-checklist li span { color: var(--muted); line-height: 1.45; }
.osm-map-wrap { display: grid; gap: 10px; }
.osm-status-bar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 8px 12px;
  border-radius: var(--r-sm);
  background: var(--surface);
  border: 1px solid var(--line);
}
.osm-recenter-btn { min-height: 36px; padding: 4px 12px; font-size: var(--t-label); }
.osm-picker { display: grid; gap: 6px; margin-bottom: var(--s-2); }
.osm-map {
  position: relative;
  height: 280px;
  width: 100%;
  border-radius: var(--r-md);
  overflow: hidden;
  border: 1px solid var(--line);
  background: var(--surface);
  z-index: 0;
}
.osm-map--picker { height: 220px; cursor: crosshair; }
.osm-map--live { height: 380px; }
@media (max-width: 639px) { .osm-map--live { height: 300px; } }
.osm-tiles { position: absolute; inset: 0; pointer-events: none; }
.osm-tile {
  position: absolute;
  width: 256px;
  height: 256px;
  max-width: none;
  user-select: none;
  pointer-events: none;
}
.osm-route-svg {
  position: absolute;
  left: 50%;
  top: 50%;
  width: 1280px;
  height: 768px;
  max-width: none;
  transform: translate(-50%, -50%);
  pointer-events: none;
  z-index: 1;
}
.osm-pin {
  position: absolute;
  width: 18px;
  height: 18px;
  border-radius: 50%;
  border: 3px solid #ffffff;
  box-shadow: 0 2px 8px rgba(31, 48, 56, 0.35);
  transform: translate(-50%, -50%);
  z-index: 2;
}
.osm-controls {
  position: absolute;
  right: 10px;
  bottom: 10px;
  display: flex;
  gap: 6px;
  z-index: 3;
}
.osm-ctrl-btn {
  display: inline-grid;
  place-items: center;
  min-width: 44px;
  min-height: 44px;
  padding: 0 12px;
  border: 1px solid var(--line);
  border-radius: var(--r-sm);
  background: rgba(255, 255, 255, 0.94);
  color: var(--ink);
  font-weight: 600;
  text-decoration: none;
  cursor: pointer;
}
.osm-click-grid {
  position: absolute;
  inset: 0;
  display: grid;
  grid-template-columns: repeat(5, 1fr);
  grid-template-rows: repeat(3, 1fr);
  z-index: 1;
}
.osm-click-cell {
  display: block;
  border: 1px solid rgba(31, 48, 56, 0.06);
  transition: background .12s ease;
}
.osm-click-cell:hover { background: rgba(13, 116, 128, 0.14); }
.osm-legend {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px 16px;
  font-size: var(--t-label);
  color: var(--muted);
}
.osm-legend i {
  display: inline-block;
  width: 10px;
  height: 10px;
  border-radius: 50%;
  margin-right: 4px;
  vertical-align: middle;
}
.osm-attr { margin-left: auto; }
.rider-badge {
  display: inline-flex;
  align-items: center;
  padding: 4px 11px;
  border-radius: var(--r-btn);
  border: 1px solid var(--line);
  background: var(--surface);
  color: var(--ink);
  font-size: var(--t-label);
  font-weight: 500;
  text-transform: capitalize;
  white-space: nowrap;
}
.rider-badge--accent {
  background: color-mix(in oklab, var(--accent) 12%, var(--card));
  border-color: color-mix(in oklab, var(--accent) 30%, transparent);
  color: var(--accent);
}
.rider-badge--ok {
  background: #ecfdf5;
  border-color: #a7f3d0;
  color: #065f46;
}
.rider-badge--warn {
  background: #fffbeb;
  border-color: #fde68a;
  color: #92400e;
}
.rider-badge--danger {
  background: #fef2f2;
  border-color: #fecaca;
  color: #991b1b;
}
.rider-panel {
  border-top: 1px solid var(--line);
  padding-top: var(--s-5);
  display: grid;
  gap: var(--s-3);
}
.rider-panel--highlight {
  padding: var(--s-4);
  border: 1px solid color-mix(in oklab, var(--accent) 28%, transparent);
  border-radius: var(--r-md);
  background: color-mix(in oklab, var(--accent) 4%, var(--card));
}
.rider-btn-sm {
  min-height: 44px;
  height: 44px;
  padding: 0 16px;
  font-size: var(--t-small);
}
.rider-items-ledger {
  list-style: none;
  margin: 0;
  padding: 0;
  border-top: 1px solid var(--line);
}
.rider-items-ledger li {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 12px;
  padding: 12px 0;
  border-bottom: 1px solid var(--line);
}
.rider-items-ledger li > div {
  display: grid;
  gap: 2px;
}
.rider-ledger-amt {
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
}
.rider-item-row {
  padding: var(--s-4);
  border: 1px solid var(--line);
  border-radius: var(--r-md);
  background: var(--bg);
  display: grid;
  gap: var(--s-3);
}
.rider-item-row__head {
  display: flex;
  justify-content: space-between;
  align-items: flex-start;
  gap: 10px;
}
.rider-item-row__head > div {
  display: grid;
  gap: 2px;
}
.rider-item-row__foot {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
}
.rider-reconcile-foot {
  padding-top: var(--s-2);
}
.rider-form-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: var(--s-3);
}
.rider-check {
  display: flex;
  align-items: center;
  gap: 8px;
  min-height: 44px;
  font-size: var(--t-small);
  cursor: pointer;
}
.rider-check input[type="checkbox"] {
  width: 18px;
  height: 18px;
  accent-color: var(--accent);
}
.rider-timeline {
  list-style: none;
  margin: 0;
  padding: 0 0 0 18px;
  border-left: 2px solid var(--line-strong);
  display: grid;
  gap: 10px;
  font-size: var(--t-small);
  color: var(--ink);
}
.rider-timeline li {
  position: relative;
}
.rider-timeline li::before {
  content: "";
  position: absolute;
  left: -23px;
  top: 6px;
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: var(--accent);
}
.rider-chat {
  display: grid;
  gap: 10px;
  max-height: 280px;
  overflow-y: auto;
  padding-right: 4px;
}
.rider-msg {
  padding: 12px 14px;
  border-radius: var(--r-md);
  background: var(--surface);
  display: grid;
  gap: 4px;
  font-size: var(--t-small);
  max-width: 88%;
}
.rider-msg--self {
  justify-self: end;
  background: color-mix(in oklab, var(--accent) 12%, var(--card));
  border: 1px solid color-mix(in oklab, var(--accent) 24%, transparent);
}
.rider-msg__head {
  display: flex;
  align-items: baseline;
  gap: 8px;
}
.rider-mobile-nav {
  display: none;
}
.rider-back-queue {
  display: inline-flex;
  align-items: center;
  min-height: 44px;
  padding: 0 14px;
  border-radius: var(--r-btn);
  border: 1px solid var(--line);
  background: var(--bg);
  color: var(--ink);
  font-size: var(--t-small);
  font-weight: 500;
  text-decoration: none;
}
.rider-quick-row, .rider-chat-chips {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  margin-top: 4px;
}
.rider-pay-pill {
  display: inline-flex;
  align-items: center;
  padding: 2px 10px;
  border-radius: var(--r-btn);
  border: 1px solid var(--line);
  background: var(--surface);
  color: var(--ink);
  font-size: var(--t-label);
  font-weight: 600;
}
.rider-pay-pill--cod {
  background: #fffbeb;
  border-color: #fde68a;
  color: #92400e;
}
.rider-pay-pill--ok {
  background: #ecfdf5;
  border-color: #a7f3d0;
  color: #065f46;
}
.rider-chip-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-height: 44px;
  padding: 0 12px;
  border-radius: var(--r-btn);
  border: 1px solid var(--line);
  background: var(--card);
  color: var(--ink);
  font: 500 var(--t-label)/1 var(--font-text);
  cursor: pointer;
  transition: border-color .15s var(--ease), background-color .15s var(--ease);
}
.rider-chip-btn:hover { border-color: var(--accent); background: color-mix(in oklab, var(--accent) 6%, var(--card)); }
.rider-disclosure {
  padding-top: var(--s-4);
}
.rider-disclosure__summary {
  list-style: none;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  min-height: 44px;
  font-size: 18px;
  font-weight: 600;
  color: var(--ink);
  cursor: pointer;
}
.rider-disclosure__summary::-webkit-details-marker { display: none; }
.rider-disclosure__body {
  display: grid;
  gap: var(--s-3);
  margin-top: var(--s-3);
}
.rider-actionbar__form { width: 100%; }
.rider-actionbar__btn { width: 100%; min-height: 48px; justify-content: center; }
@media (max-width: 1023px) {
  .rider-kpis { grid-template-columns: repeat(2, minmax(0, 1fr)); }
  .rider-layout { grid-template-columns: 1fr; }
  .rider-layout.has-selection .rider-workspace { order: -1; }
  .rider-mobile-nav {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding-bottom: var(--s-2);
    border-bottom: 1px solid var(--line);
  }
  .rider-stepper { grid-template-columns: repeat(2, minmax(0, 1fr)); }
  .rider-summary-grid { grid-template-columns: repeat(2, minmax(0, 1fr)); }
}
@media (max-width: 639px) {
  .rider-page main > section.rider-shell {
    padding-top: calc(var(--nav) + var(--s-4));
    padding-bottom: calc(var(--s-6) + var(--bar));
  }
  .rider-page.has-actionbar .auth-footer {
    padding-bottom: calc(var(--s-6) + var(--bar));
  }
  .rider-topbar { gap: var(--s-3); padding-bottom: var(--s-4); }
  .rider-topbar__head h1 { font-size: clamp(24px, 6vw, 30px); }
  .rider-kpis {
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--s-2);
  }
  .rider-kpi { padding: var(--s-3); border-radius: var(--r-md); }
  .rider-kpi strong { font-size: 22px; }
  .rider-filters {
    flex-wrap: nowrap;
    overflow-x: auto;
    padding-bottom: 4px;
    scrollbar-width: thin;
  }
  .rider-filter { flex: 0 0 auto; }
  .rider-form-grid, .rider-checklist { grid-template-columns: 1fr; }
  .rider-stepper {
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 6px;
    padding: 10px 8px;
  }
  .rider-step {
    flex-direction: column;
    align-items: center;
    text-align: center;
    gap: 4px;
  }
  .rider-step__copy span { display: none; }
  .rider-step__copy strong { font-size: 12px; }
  .rider-summary-grid {
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--s-2);
  }
  .rider-queue, .rider-workspace { padding: var(--s-4); border-radius: var(--r-md); gap: var(--s-4); }
  .rider-topbar__actions { width: 100%; }
  .rider-topbar__actions .btn { width: 100%; justify-content: center; }
  .rider-route-actions .btn { flex: 1 1 140px; }
  .rider-shell .auth-input { font-size: 16px; min-height: 48px; }
}

/* Vendor portal (tasteskill 2.5.1 cool-white-slate + Host Grotesk) */
.vendor-page main > section.vendor-shell {
  height: auto;
  min-height: calc(100svh - var(--nav));
  padding-top: calc(var(--nav) + var(--s-6));
  padding-bottom: var(--s-8);
}
.vendor-page main > section.vendor-shell > .wrap {
  height: auto;
  display: grid;
  gap: var(--s-5);
}
#vendor-h, #inventory, #incoming, #product-editor, #vendor-chat {
  scroll-margin-top: calc(var(--nav) + var(--s-4));
}
.vendor-topbar {
  display: flex;
  flex-wrap: wrap;
  justify-content: space-between;
  align-items: flex-end;
  gap: var(--s-5);
  padding-bottom: var(--s-5);
  border-bottom: 1px solid var(--line);
}
.vendor-topbar__head {
  display: grid;
  gap: var(--s-2);
  max-width: 680px;
}
.vendor-eyebrow {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--s-2);
}
.vendor-topbar__head h1 {
  font-size: clamp(30px, 2.2vw + 20px, 44px);
  line-height: 1.08;
  letter-spacing: var(--display-tracking);
  font-weight: var(--display-weight);
  margin: 2px 0 0;
}
.vendor-lead {
  margin: 0;
  color: var(--ink);
  opacity: 0.86;
  line-height: 1.55;
  max-width: 60ch;
}
.vendor-topbar__actions {
  display: flex;
  align-items: center;
  gap: var(--s-3);
  flex-wrap: wrap;
}
.vendor-kpis {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: var(--s-4);
}
.vendor-kpi {
  background: var(--card);
  border: 1px solid var(--line);
  border-radius: var(--r-lg);
  padding: var(--s-5);
  display: grid;
  gap: 6px;
}
.vendor-kpi strong {
  font-size: clamp(24px, 1.5vw + 16px, 32px);
  line-height: 1.08;
  letter-spacing: -0.025em;
  font-weight: 600;
  font-variant-numeric: tabular-nums;
  color: var(--ink);
  overflow-wrap: anywhere;
}
.vendor-kpi span:last-child {
  font-size: var(--t-small);
  color: var(--muted);
}
.vendor-layout {
  display: grid;
  grid-template-columns: minmax(0, 1.45fr) minmax(340px, 0.95fr);
  gap: var(--s-5);
  align-items: start;
}
.vendor-main {
  display: grid;
  gap: var(--s-5);
  min-width: 0;
}
.vendor-side {
  display: grid;
  gap: var(--s-5);
  min-width: 0;
}
.vendor-panel {
  background: var(--card);
  border: 1px solid var(--line);
  border-radius: var(--r-lg);
  padding: var(--s-6);
  display: grid;
  gap: var(--s-4);
}
.vendor-panel__head {
  display: flex;
  justify-content: space-between;
  align-items: flex-end;
  flex-wrap: wrap;
  gap: var(--s-3);
}
.vendor-panel__head h2 {
  font-size: clamp(22px, 0.9vw + 18px, 28px);
  line-height: 1.15;
  letter-spacing: -0.025em;
  font-weight: var(--display-weight);
  margin: 4px 0 0;
}
.vendor-subhead {
  font-size: clamp(20px, 0.8vw + 17px, 24px);
  line-height: 1.22;
  letter-spacing: -0.02em;
  font-weight: var(--display-weight);
  margin: 0;
}
.vendor-search {
  display: flex;
  gap: var(--s-2);
  align-items: center;
  flex: 1 1 300px;
  justify-content: flex-end;
}
.vendor-search .auth-input {
  min-height: 44px;
  font-size: var(--t-body);
  flex: 1 1 220px;
  max-width: 320px;
}
.vendor-filters {
  display: flex;
  flex-wrap: wrap;
  gap: var(--s-2);
}
.vendor-pill {
  display: inline-flex;
  align-items: center;
  min-height: 44px;
  padding: 0 16px;
  border-radius: var(--r-btn);
  border: 1px solid var(--line);
  background: var(--bg);
  color: var(--ink);
  text-decoration: none;
  font-size: var(--t-small);
  font-weight: 500;
  transition: transform 0.18s var(--ease), border-color 0.18s var(--ease), background 0.18s var(--ease);
}
.vendor-pill:hover {
  transform: translateY(-2px);
  border-color: var(--line-strong);
}
.vendor-pill.is-active {
  background: var(--accent);
  color: var(--accent-ink);
  border-color: var(--accent);
}
.vendor-status {
  display: inline-flex;
  align-items: center;
  padding: 4px 10px;
  border-radius: var(--r-btn);
  border: 1px solid var(--line);
  background: var(--surface);
  color: var(--ink);
  font-size: var(--t-label);
  font-weight: 500;
  white-space: nowrap;
}
.vendor-status--ok {
  background: color-mix(in oklab, var(--accent) 12%, var(--card));
  border-color: color-mix(in oklab, var(--accent) 30%, transparent);
  color: var(--accent);
}
.vendor-status--warn {
  background: #fef2f2;
  border-color: #fecaca;
  color: #991b1b;
}
.vendor-onboarding {
  display: grid;
  grid-template-columns: minmax(0, 1.15fr) minmax(240px, 0.85fr);
  gap: var(--s-5);
  align-items: stretch;
  padding-top: var(--s-2);
  border-top: 1px solid var(--line);
}
.vendor-onboarding__copy {
  display: grid;
  gap: var(--s-3);
  align-content: start;
}
.vendor-onboarding__copy .t-body {
  margin: 0;
  line-height: 1.55;
}
.vendor-onboarding__media {
  border-radius: var(--r-md);
  overflow: hidden;
  background: var(--surface);
  min-height: 260px;
}
.vendor-onboarding__media img {
  width: 100%;
  height: 100%;
  object-fit: cover;
  display: block;
  transition: transform 0.35s var(--ease);
}
.vendor-onboarding:hover .vendor-onboarding__media img {
  transform: scale(1.025);
}
.vendor-steps {
  list-style: none;
  margin: 0;
  padding: 0;
  display: grid;
  gap: 0;
  border-top: 1px solid var(--line);
}
.vendor-steps li {
  padding: 12px 0;
  border-bottom: 1px solid var(--line);
  display: grid;
  gap: 2px;
  font-size: var(--t-body);
}
.vendor-steps li strong {
  font-weight: 500;
  color: var(--ink);
}
.vendor-steps li.is-done strong::before {
  content: "✓ ";
  color: var(--accent);
  font-weight: 700;
}
.vendor-steps li span {
  font-size: var(--t-small);
  color: var(--muted);
}
.vendor-presets {
  display: grid;
  gap: var(--s-2);
  padding-top: var(--s-1);
}
.vendor-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(270px, 1fr));
  gap: var(--s-4);
}
.vendor-product {
  background: var(--bg);
  border: 1px solid var(--line);
  border-radius: var(--r-md);
  overflow: hidden;
  display: flex;
  flex-direction: column;
  transition: transform 0.2s var(--ease), border-color 0.2s var(--ease);
}
.vendor-product:hover {
  transform: translateY(-2px);
  border-color: var(--line-strong);
}
.vendor-product__media {
  height: 168px;
  background: var(--surface);
  overflow: hidden;
}
.vendor-product__no-photo {
  display: grid;
  width: 100%;
  height: 100%;
  place-items: center;
  color: var(--text-muted);
  background: var(--surface-muted);
  font-size: 0.875rem;
}
.vendor-product__media img {
  width: 100%;
  height: 100%;
  object-fit: cover;
  display: block;
  transition: transform 0.35s var(--ease);
}
.vendor-product:hover .vendor-product__media img {
  transform: scale(1.03);
}
.vendor-product__body {
  padding: var(--s-4);
  display: flex;
  flex-direction: column;
  gap: var(--s-3);
  flex: 1;
}
.vendor-product__top {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--s-2);
}
.vendor-product__body h3 {
  margin: 0;
}
.vendor-product__price-row {
  display: flex;
  align-items: baseline;
  gap: var(--s-2);
  flex-wrap: wrap;
}
.vendor-price-tag {
  font-size: 20px;
  font-weight: 600;
  font-variant-numeric: tabular-nums;
  color: var(--ink);
}
.vendor-inline-form {
  display: grid;
  gap: 6px;
}
.vendor-inline-row {
  display: flex;
  gap: var(--s-2);
  align-items: center;
}
.vendor-inline-row .auth-input {
  min-height: 44px;
  font-size: var(--t-body);
  min-width: 0;
  flex: 1;
}
.vendor-btn-sm {
  min-height: 44px;
  padding-inline: 16px;
  white-space: nowrap;
}
.vendor-product__actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--s-2);
  margin-top: auto;
}
.vendor-orders-list {
  display: grid;
  gap: 0;
  border-top: 1px solid var(--line);
}
.vendor-order-row {
  padding: var(--s-4) 0;
  border-bottom: 1px solid var(--line);
  display: grid;
  gap: var(--s-2);
}
.vendor-order-row__top {
  display: flex;
  justify-content: space-between;
  align-items: flex-start;
  gap: var(--s-3);
}
.vendor-order-row__top h3 {
  margin: 2px 0 0;
}
.vendor-order-row__foot {
  display: flex;
  flex-wrap: wrap;
  gap: var(--s-2);
}
.vendor-field-pair {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: var(--s-3);
}
.vendor-textarea {
  min-height: 76px;
  padding-block: 10px;
  resize: vertical;
  font-size: var(--t-body);
}
.vendor-file-input {
  padding-block: 10px;
}
.vendor-photos {
  list-style: none;
  margin: 0;
  padding: 0;
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
  gap: var(--s-3);
}
.vendor-photo {
  display: grid;
  gap: var(--s-2);
  align-content: start;
  padding: var(--s-2);
  border: 1px solid var(--line);
  border-radius: var(--r-md);
  background: var(--bg);
}
.vendor-photo img {
  width: 100%;
  aspect-ratio: 4 / 3;
  object-fit: cover;
  border-radius: var(--r-sm);
  display: block;
}
.vendor-photo__actions { display: grid; gap: var(--s-2); }
.vendor-photo__actions .btn { width: 100%; }
.vendor-empty {
  padding: var(--s-5) 0 var(--s-2);
  display: grid;
  gap: var(--s-2);
}
.vendor-empty h3, .vendor-empty p {
  margin: 0;
}
.rider-chat-list {
  display: grid;
  gap: var(--s-2);
  max-height: 260px;
  overflow-y: auto;
}
.rider-chat-msg {
  padding: 12px 14px;
  border-radius: var(--r-sm);
  background: var(--surface);
  display: grid;
  gap: 4px;
  font-size: var(--t-body);
}
.rider-chat-msg p {
  margin: 0;
}
.sr-only {
  position: absolute;
  width: 1px;
  height: 1px;
  padding: 0;
  margin: -1px;
  overflow: hidden;
  clip: rect(0, 0, 0, 0);
  white-space: nowrap;
  border: 0;
}
.vendor-mobile-jump {
  display: none;
}
.vendor-pill--primary {
  background: var(--accent);
  color: var(--bg);
  border-color: var(--accent);
}
@media (max-width: 1023px) {
  .vendor-kpis { grid-template-columns: repeat(2, minmax(0, 1fr)); }
  .vendor-layout, .vendor-onboarding { grid-template-columns: 1fr; }
  .vendor-panel { padding: var(--s-5); }
  .vendor-search { flex: 1 1 100%; justify-content: stretch; }
  .vendor-search .auth-input { max-width: none; }
}
@media (max-width: 639px) {
  .vendor-page main > section.vendor-shell {
    padding-top: calc(var(--nav) + var(--s-4));
    padding-bottom: calc(var(--s-6) + var(--bar));
  }
  .vendor-page.has-actionbar .auth-footer {
    padding-bottom: calc(var(--s-6) + var(--bar));
  }
  .vendor-topbar { gap: var(--s-3); padding-bottom: var(--s-4); }
  .vendor-topbar__head h1 { font-size: clamp(24px, 6vw, 30px); }
  .vendor-kpis {
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--s-2);
  }
  .vendor-kpi { padding: var(--s-3); border-radius: var(--r-md); }
  .vendor-kpi strong { font-size: 22px; }
  .vendor-mobile-jump {
    display: flex;
    gap: 8px;
    overflow-x: auto;
    padding-bottom: 4px;
    margin-bottom: var(--s-4);
    scrollbar-width: thin;
  }
  .vendor-mobile-jump .vendor-pill { flex: 0 0 auto; min-height: 40px; }
  .vendor-filters {
    flex-wrap: nowrap;
    overflow-x: auto;
    padding-bottom: 4px;
    scrollbar-width: thin;
  }
  .vendor-filters .vendor-pill { flex: 0 0 auto; min-height: 40px; }
  .vendor-field-pair { grid-template-columns: 1fr; }
  .vendor-panel { padding: var(--s-4); border-radius: var(--r-md); }
  .vendor-shell .auth-input { min-height: 48px; font-size: 16px; }
  .vendor-shell .vendor-btn-sm { min-height: 44px; }
  .vendor-inline-row { flex-direction: column; align-items: stretch; }
  .vendor-inline-row .auth-input { flex: 0 0 auto; width: 100%; }
  .vendor-topbar__actions { width: 100%; }
  .vendor-topbar__actions .btn { flex: 1 1 100%; width: 100%; min-height: 46px; justify-content: center; }
  .vendor-search { flex-direction: column; align-items: stretch; flex: 0 0 auto; }
  .vendor-search .auth-input { flex: 0 0 auto; width: 100%; max-width: none; }
}
@media (prefers-reduced-motion: reduce) {
  .cust-product, .cust-product__media img, .cust-order, .rider-filter, .rider-order-card, .vendor-product, .vendor-product__media img, .vendor-pill, .vendor-onboarding__media img, .suki-chat__chip { transition: none; }
  .cust-product:hover, .cust-order:hover, .cust-product:hover .cust-product__media img, .rider-filter:hover, .rider-order-card:hover, .vendor-product:hover, .vendor-product:hover .vendor-product__media img, .vendor-pill:hover, .vendor-onboarding:hover .vendor-onboarding__media img, .suki-chat__chip:hover { transform: none; }
}

/* Shared Order Chat (tasteskill 2.5.1) */
.suki-chat {
  background: var(--card);
  border: 1px solid var(--line);
  border-radius: var(--r-lg);
  padding: var(--s-5);
  display: grid;
  gap: var(--s-4);
  scroll-margin-top: calc(var(--nav) + var(--s-4));
}
.cust-detail .suki-chat {
  background: var(--bg);
  border-radius: var(--r-md);
  padding: var(--s-4);
}
.suki-chat__head {
  display: flex;
  flex-wrap: wrap;
  justify-content: space-between;
  align-items: flex-end;
  gap: var(--s-3);
  padding-bottom: var(--s-3);
  border-bottom: 1px solid var(--line);
}
.suki-chat__head h3 {
  margin: 4px 0 0;
  font-size: clamp(19px, 0.7vw + 16px, 24px);
  line-height: 1.18;
  font-weight: var(--display-weight);
}
.suki-chat__head-actions {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--s-2);
}
.suki-chat__count {
  display: inline-flex;
  align-items: center;
  min-height: 32px;
  padding: 0 10px;
  border-radius: var(--r-btn);
  border: 1px solid var(--line);
  background: var(--surface);
  font-size: var(--t-label);
  font-weight: 500;
  color: var(--ink);
  font-variant-numeric: tabular-nums;
}
.suki-chat__action {
  min-height: 44px;
  padding-inline: 14px;
  white-space: nowrap;
}
.suki-chat__empty {
  margin: 0;
  padding: var(--s-4);
  border: 1px dashed var(--line-strong);
  border-radius: var(--r-md);
  font-size: var(--t-body);
  color: var(--muted);
  line-height: 1.5;
}
.suki-chat__list {
  display: flex;
  flex-direction: column;
  gap: var(--s-2);
  max-height: 340px;
  overflow-y: auto;
  padding-right: 4px;
}
.suki-chat__msg {
  max-width: min(540px, 88%);
  padding: 12px 14px;
  border-radius: var(--r-md);
  border: 1px solid var(--line);
  background: var(--surface);
  display: grid;
  gap: 4px;
}
.suki-chat__msg--self {
  align-self: flex-end;
  background: color-mix(in oklab, var(--accent) 10%, var(--card));
  border-color: color-mix(in oklab, var(--accent) 28%, transparent);
}
.suki-chat__meta {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px 8px;
  font-size: var(--t-label);
}
.suki-chat__meta strong {
  color: var(--ink);
  font-weight: 600;
}
.suki-chat__role {
  padding: 1px 8px;
  border-radius: var(--r-btn);
  background: var(--card);
  border: 1px solid var(--line);
  color: var(--muted);
  font-weight: 500;
}
.suki-chat__time {
  margin-left: auto;
  color: var(--muted);
  font-variant-numeric: tabular-nums;
}
.suki-chat__text {
  margin: 0;
  font-size: var(--t-body);
  line-height: 1.5;
  color: var(--ink);
  overflow-wrap: anywhere;
}
.suki-chat__chips {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}
.suki-chat__chip-form {
  margin: 0;
}
.suki-chat__chip {
  min-height: 44px;
  padding: 8px 14px;
  border-radius: var(--r-btn);
  border: 1px solid var(--line);
  background: var(--bg);
  color: var(--ink);
  font: inherit;
  font-size: var(--t-small);
  font-weight: 500;
  cursor: pointer;
  transition: transform 0.16s var(--ease), border-color 0.16s var(--ease), background 0.16s var(--ease);
}
.suki-chat__chip:hover {
  transform: translateY(-1px);
  border-color: var(--accent);
}
.suki-chat__form {
  display: grid;
  gap: 6px;
}
.suki-chat__row {
  display: flex;
  gap: var(--s-2);
  align-items: center;
}
.suki-chat__row .auth-input {
  min-height: 44px;
  font-size: var(--t-body);
  min-width: 0;
  flex: 1;
}
.suki-chat__send {
  min-height: 44px;
  padding-inline: 20px;
  white-space: nowrap;
}
@media (max-width: 639px) {
  .suki-chat {
    padding: var(--s-4);
    border-radius: var(--r-md);
  }
  .suki-chat__msg {
    max-width: 100%;
  }
  .suki-chat__row {
    flex-direction: column;
    align-items: stretch;
  }
  .suki-chat__send, .suki-chat__head-actions .suki-chat__action {
    width: 100%;
    justify-content: center;
  }
}

/* Admin Console (tasteskill 2.5.1) */
.admin-tabs {
  display: flex;
  flex-wrap: wrap;
  gap: var(--s-2);
}
.admin-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(320px, 1fr));
  gap: var(--s-4);
}
.admin-card {
  background: var(--bg);
  border: 1px solid var(--line);
  border-radius: var(--r-md);
  padding: var(--s-4);
  display: grid;
  gap: var(--s-3);
  align-content: start;
}
.admin-card__head {
  display: flex;
  justify-content: space-between;
  align-items: flex-start;
  gap: var(--s-2);
}
.admin-card__head h3 {
  margin: 2px 0 0;
}
.admin-dl {
  margin: 0;
  display: grid;
  gap: 8px;
}
.admin-dl div {
  display: flex;
  justify-content: space-between;
  gap: 12px;
  font-size: var(--t-small);
  border-bottom: 1px solid var(--line);
  padding-bottom: 6px;
}
.admin-dl dt {
  color: var(--muted);
}
.admin-dl dd {
  margin: 0;
  color: var(--ink);
  font-weight: 500;
  text-align: right;
  overflow-wrap: anywhere;
}
.admin-actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--s-2);
}
.admin-actions form {
  margin: 0;
}
.admin-split {
  display: grid;
  grid-template-columns: minmax(0, 1fr) minmax(0, 1.15fr);
  gap: var(--s-5);
  align-items: start;
}
.admin-table-wrap {
  overflow-x: auto;
  border: 1px solid var(--line);
  border-radius: var(--r-md);
}
.admin-table {
  width: 100%;
  border-collapse: collapse;
  font-size: var(--t-small);
}
.admin-table th, .admin-table td {
  padding: 12px 14px;
  text-align: left;
  border-bottom: 1px solid var(--line);
  vertical-align: top;
}
.admin-table th {
  font-size: var(--t-label);
  font-weight: 600;
  color: var(--muted);
  background: var(--surface);
  white-space: nowrap;
}
.admin-table tr:last-child td {
  border-bottom: 0;
}
.admin-settings-grid {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: var(--s-3);
}
@media (max-width: 1023px) {
  .admin-split { grid-template-columns: 1fr; }
  .admin-settings-grid { grid-template-columns: repeat(2, minmax(0, 1fr)); }
}
@media (max-width: 639px) {
  .admin-grid, .admin-settings-grid { grid-template-columns: 1fr; }
  .admin-tabs {
    flex-wrap: nowrap;
    overflow-x: auto;
    padding-bottom: 4px;
  }
  .admin-tabs .vendor-pill { flex: 0 0 auto; }
  .admin-actions .btn { width: 100%; justify-content: center; }
}
"#
}
