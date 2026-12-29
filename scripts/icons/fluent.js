// The Fluent icons (variant C): soft shapes laid over each other, one light from the top left, no outlines, as Windows 11's
// own app icons are built. Drawn for Fluent Rust. Used by ../make-icons.mjs, after art.js (hexToRgb, rgbToHex, mix, gearPath).

  // `hex` with its hue turned by `turn` degrees and moved to white (light > 0) or black
  function shade(hex, turn, light) {
    const [r, g, b] = hexToRgb(hex).map(v => v / 255), hi = Math.max(r, g, b), lo = Math.min(r, g, b), d = hi - lo, l = (hi + lo) / 2;
    const s = d ? d / (1 - Math.abs(2 * l - 1)) : 0;
    let h = !d ? 0 : hi === r ? ((g - b) / d) % 6 : hi === g ? (b - r) / d + 2 : (r - g) / d + 4;
    h = (h * 60 + turn + 360) % 360;
    const f = n => { const k = (n + h / 30) % 12; return 255 * (l - s * Math.min(l, 1 - l) * Math.max(-1, Math.min(k - 3, 9 - k, 1))); };
    const c = rgbToHex(f(0), f(8), f(4));
    return mix(c, light > 0 ? "#FFFFFF" : "#000000", Math.abs(light));
  }
  // a gear about 0,0 (gearPath draws it about 32,32)
  const gear = (path, fill, wide = 3) => `<path transform="translate(-32 -32)" d="${path}" fill="${fill}" stroke="${fill}" stroke-width="${wide}" stroke-linejoin="round"/>`;

  function fluentSvg(id, acc) {
    const A = `url(#a)`, B = `url(#b)`, C = `url(#c)`, W = `url(#w)`, R = `url(#r)`, deep = shade(acc, 14, -0.42), soft = shade(acc, -8, 0.62);
    const S = `filter="url(#s)"`, line = (d, col, w) => `<path d="${d}" fill="none" stroke="${col}" stroke-width="${w}" stroke-linecap="round" stroke-linejoin="round"/>`;
    const art = {
      // the mark of the project: an F of three ribbons, the last one rust
      "app": () => `<rect x="11" y="7" width="17" height="50" rx="8.5" fill="url(#f2)"/>
        <rect x="11" y="7" width="43" height="17" rx="8.5" fill="url(#f1)" ${S}/>
        <rect x="20" y="29.5" width="27" height="15.5" rx="7.75" fill="${R}" ${S}/>`,
      // the folder alone: its handle is drawn over it in Windows' accent (common/src/icons/folder.rs)
      "folder": () => `<g transform="translate(-5.93 -8) scale(1.185)"><path d="M5 17a6 6 0 0 1 6-6h11.6a6 6 0 0 1 4.3 1.8L31 17h22a6 6 0 0 1 6 6v29.25a5 5 0 0 1-5 5H10a5 5 0 0 1-5-5z" fill="url(#y2)"/>
        <path d="M5 28a6 6 0 0 1 6-6h14.5a6 6 0 0 0 3.6-1.2l1.6-1.2A8 8 0 0 1 35.5 18H53a6 6 0 0 1 6 6v28.25a6 6 0 0 1-6 6H11a6 6 0 0 1-6-6z" fill="url(#y1)" ${S}/></g>`,
      "explorer": () => `<g transform="translate(-5.93 -8) scale(1.185)"><path d="M5 17a6 6 0 0 1 6-6h11.6a6 6 0 0 1 4.3 1.8L31 17h22a6 6 0 0 1 6 6v29.25a5 5 0 0 1-5 5H10a5 5 0 0 1-5-5z" fill="url(#y2)"/>
        <path d="M5 28a6 6 0 0 1 6-6h14.5a6 6 0 0 0 3.6-1.2l1.6-1.2A8 8 0 0 1 35.5 18H53a6 6 0 0 1 6 6v28.25a6 6 0 0 1-6 6H11a6 6 0 0 1-6-6z" fill="url(#y1)" ${S}/>
        <path d="M17 58.25v-5.5a5.5 5.5 0 0 1 5.5-5.5h19a5.5 5.5 0 0 1 5.5 5.5v5.5z" fill="${R}"/><rect x="25" y="51.75" width="14" height="2.6" rx="1.3" fill="#8A2E0C" fill-opacity=".55"/></g>`,
      "settings": () => `<g transform="translate(32 32)">${gear(gearPath(8, 26, 20.5, 0.5), "url(#g1)")}<circle r="13.5" fill="#F4F7FA"/><circle r="10" fill="url(#u2)" ${S}/></g>`,
      "topbar": () => `<g transform="translate(32 32)">${gear(gearPath(8, 26, 20.5, 0.5), "url(#g1)")}<circle r="13.5" fill="#F4F7FA"/><circle r="10" fill="url(#u2)" ${S}/></g>`,
      "rust-search": () => `${line("M40 40L53 53", B, 10)}<circle cx="26.5" cy="26.5" r="21" fill="${A}"/><circle cx="26.5" cy="26.5" r="14" fill="${W}"/><path d="M17.5 26a9 9 0 0 1 9-9" fill="none" stroke="${soft}" stroke-width="3" stroke-linecap="round"/>`,
      "rtaskmgr": () => `<rect x="4" y="9" width="56" height="46" rx="8" fill="url(#u2)"/><path d="M4 33c6 0 7-12 14-12s8 14 14 14 7-14 14-14 8 9 14 10v16a8 8 0 0 1-8 8H12a8 8 0 0 1-8-8z" fill="url(#u1)" ${S}/>
        <path d="M4 44c6 0 8-7 14-7s8 7 14 7 8-8 14-8 8 5 14 6v5a8 8 0 0 1-8 8H12a8 8 0 0 1-8-8z" fill="#E3F6FF" fill-opacity=".8"/>`,
      "wiztree": () => `<rect x="6" y="6" width="29" height="52" rx="7" fill="${A}"/><rect x="38" y="6" width="20" height="24" rx="6" fill="${B}"/><rect x="38" y="33" width="20" height="25" rx="6" fill="${C}"/>`,
      "photoview": () => `<rect x="16" y="5" width="43" height="43" rx="9" fill="url(#t2)"/><rect x="5" y="14" width="45" height="45" rx="9" fill="url(#t1)" ${S}/><circle cx="37" cy="27" r="4.500" fill="#FFF"/>
        <path d="M5 47l13-13a5 5 0 0 1 7 0l22 22a9 9 0 0 1-6 3H14a9 9 0 0 1-9-9z" fill="#0B6B6E"/><path d="M27 59l9-9.500a4.500 4.500 0 0 1 6.500 0l4.800 4.900A9 9 0 0 1 41 59z" fill="#D9FFF6"/>`,
      "calc": () => `<rect x="10" y="4" width="44" height="56" rx="8" fill="url(#g1)"/><rect x="16" y="10" width="32" height="13" rx="3.500" fill="url(#u3)"/>
        ${[0, 1, 2].map(r => [0, 1].map(c => `<rect x="${16 + c * 11.500}" y="${28 + r * 9.300}" width="9" height="7" rx="2.200" fill="#EEF2F6"/>`).join("")).join("")}<rect x="39" y="28" width="9" height="7" rx="2.200" fill="#7FD3FF"/><rect x="39" y="37.300" width="9" height="16.300" rx="2.200" fill="url(#u2)"/>`,
      "notepad": () => `<rect x="9" y="20" width="46" height="40" rx="6" fill="#D8702A"/><rect x="9" y="8" width="46" height="48" rx="6" fill="url(#u3)"/>
        ${[18, 27.300, 36.700, 46].map(x => `<rect x="${x - 2}" y="3.500" width="4" height="10" rx="2" fill="#1B6E9C"/>`).join("")}${line("M18 25h28", "#0F5C86", 4)}${line("M18 35h28", "#0F5C86", 4)}${line("M18 45h17", "#0F5C86", 4)}`,
      "regedit": () => `${[[5, 23, 1], [23, 23, 3], [5, 41, 3], [23, 41, 1], [41, 41, 2], [41, 23, 1], [5, 5, 2]].map(([x, y, n]) => `<rect x="${x}" y="${y}" width="17" height="17" rx="4" fill="url(#u${n})"/>`).join("")}
        <rect x="26" y="4" width="15" height="15" rx="4" fill="url(#u3)" transform="rotate(-14 33 11)" ${S}/><rect x="45" y="3" width="13" height="13" rx="3.500" fill="url(#u1)" transform="rotate(20 51 9)" ${S}/>`,
      "events": () => `<rect x="8" y="7" width="44" height="50" rx="7" fill="${W}"/><path d="M8 20v-6a7 7 0 0 1 7-7h30a7 7 0 0 1 7 7v6z" fill="${A}"/>${line("M17 30h17", soft, 3.6)}${line("M17 39h13", soft, 3.6)}
        <circle cx="45" cy="45" r="14" fill="${B}" ${S}/>${line("M45 38v8", "#FFF", 4)}<circle cx="45" cy="52" r="2.3" fill="#FFF"/>`,
      "devices": () => `<path d="M20 50h18v5H20z" fill="${deep}"/><rect x="4" y="9" width="49" height="37" rx="6" fill="${A}"/><path d="M4 34l12-11a5 5 0 0 1 6.6 0L47 46H10a6 6 0 0 1-6-6z" fill="#FFF" fill-opacity=".28"/><rect x="14" y="52" width="30" height="5" rx="2.5" fill="${B}"/>
        <rect x="40" y="24" width="20" height="34" rx="5" fill="${W}" ${S}/><rect x="43" y="28" width="14" height="22" rx="2.5" fill="${C}"/><rect x="47" y="53" width="6" height="2" rx="1" fill="${deep}"/>`,
      "disks": () => `<path d="M14.5 15a6 6 0 0 1 5.6-4h23.8a6 6 0 0 1 5.6 4L59 38H5z" fill="${W}"/><rect x="5" y="31" width="54" height="23" rx="7" fill="${A}"/>${line("M14 42.5h20", "#FFF", 4)}<circle cx="48" cy="42.5" r="3.6" fill="${R}"/>`,
      "player": () => `<circle cx="32" cy="32" r="28" fill="url(#m1)"/><circle cx="32" cy="32" r="23" fill="url(#m2)"/><path d="M25.500 22.500a2.500 2.500 0 0 1 3.800-2.100l15 9.400a2.500 2.500 0 0 1 0 4.300l-15 9.400a2.500 2.500 0 0 1-3.800-2.100z" fill="#FFF" ${S}/>`,
      "notify": () => `<circle cx="32" cy="51" r="8" fill="${B}"/><path d="M32 5a18.5 18.5 0 0 1 18.5 18.5v10.3l4.9 10.3A3.5 3.5 0 0 1 52.2 49H11.8a3.5 3.5 0 0 1-3.2-4.9l4.9-10.3V23.5A18.5 18.5 0 0 1 32 5z" fill="${A}" ${S}/>`,
      "services": () => `<g transform="translate(24 24) scale(.78)">${gear(gearPath(8, 25.5, 19.6, 0.52), A)}<circle r="9.5" fill="${W}"/></g><g transform="translate(45 45) scale(.56)" ${S}>${gear(gearPath(8, 25.5, 19.6, 0.52), R)}<circle r="9.5" fill="${W}"/></g>`,
      "tasks": () => `<rect x="7" y="7" width="44" height="50" rx="7" fill="${W}"/><path d="M7 20v-6a7 7 0 0 1 7-7h30a7 7 0 0 1 7 7v6z" fill="${A}"/>${line("M16 30h18", soft, 3.6)}${line("M16 39h11", soft, 3.6)}
        <circle cx="44" cy="44" r="15" fill="${B}" ${S}/>${line("M44 35.5V45l6 4", "#FFF", 3.6)}`,
      "environment": () => `<rect x="5" y="9" width="54" height="46" rx="8" fill="${A}"/>${line("M24 20c-5 0-5 3-5 6s-1 6-4 6c3 0 4 3 4 6s0 6 5 6", W, 4)}${line("M40 20c5 0 5 3 5 6s1 6 4 6c-3 0-4 3-4 6s0 6-5 6", W, 4)}<circle cx="32" cy="32" r="3.8" fill="${R}"/>`,
      "sysinfo": () => `<path d="M24 46h16l2 11H22z" fill="${deep}"/><rect x="17" y="54" width="30" height="5" rx="2.500" fill="${B}"/><rect x="5" y="7" width="54" height="41" rx="8" fill="${A}"/>
        <circle cx="32" cy="27.500" r="14" fill="${W}" ${S}/>${line("M32 26.500v8", soft, 4.2)}<circle cx="32" cy="20.500" r="2.600" fill="${R}"/>`,
      "firewall": () => `<rect x="4" y="10" width="50" height="42" rx="7" fill="${A}"/>${line("M4 24h50M4 38h50M20 10v14M37 24v14M20 38v14", W, 3.4)}
        <path d="M45 27c5 3.500 9.500 4.300 14 4.600v12c0 8-5.500 13-14 16-8.500-3-14-8-14-16v-12c4.500-.3 9-1.100 14-4.600z" fill="${R}" ${S}/>${line("M39 44l4.500 4.500 8-9", "#FFF", 3.8)}`,
      "shares": () => `<path d="M5 17a6 6 0 0 1 6-6h11.600a6 6 0 0 1 4.300 1.800L31 17h22a6 6 0 0 1 6 6v26a5 5 0 0 1-5 5H10a5 5 0 0 1-5-5z" fill="url(#y2)"/><path d="M5 28a6 6 0 0 1 6-6h42a6 6 0 0 1 6 6v21a6 6 0 0 1-6 6H11a6 6 0 0 1-6-6z" fill="url(#y1)" ${S}/>
        <circle cx="24" cy="35" r="5.800" fill="${W}"/><circle cx="41" cy="35" r="5.800" fill="${W}"/><path d="M14 52a10 9 0 0 1 20 0zM31 52a10 9 0 0 1 20 0z" fill="${W}"/>`,
      "certificates": () => `<rect x="5" y="8" width="54" height="40" rx="7" fill="${W}"/><path d="M5 19v-4a7 7 0 0 1 7-7h40a7 7 0 0 1 7 7v4z" fill="${A}"/>${line("M14 28h22", soft, 3.6)}${line("M14 37h13", soft, 3.6)}
        <path d="M38 44v16l7-4.500 7 4.500V44z" fill="${deep}"/><circle cx="45" cy="39" r="11" fill="${R}" ${S}/><circle cx="45" cy="39" r="4.500" fill="${W}"/>`,
      "queue": () => `<rect x="17" y="6" width="30" height="24" rx="5" fill="${soft}"/><rect x="5" y="20" width="54" height="29" rx="8" fill="${A}" ${S}/><circle cx="50" cy="28.5" r="2.8" fill="${R}"/>
        <rect x="15" y="35" width="34" height="23" rx="5" fill="${W}" ${S}/>${line("M23 43.5h18", soft, 3.4)}${line("M23 50.5h11", soft, 3.4)}`,
      "reshell": () => `<rect x="6" y="6" width="52" height="52" rx="12" fill="${A}"/>${line("M44.5 25A15 15 0 1 0 47 32", W, 5)}${line("M46 15.5V25.5H36", W, 5)}`,
      "debloat": () => `<path d="M32 5c7 5.5 14 7 21 7.5a3 3 0 0 1 3 3V30c0 14-9 23-22.7 28.5a3.5 3.5 0 0 1-2.6 0C17 53 8 44 8 30V15.5a3 3 0 0 1 3-3C18 12 25 10.5 32 5z" fill="${A}"/>
        <path d="M32 5c7 5.5 14 7 21 7.5a3 3 0 0 1 3 3V30c0 14-9 23-22.7 28.5L32 58.7z" fill="${deep}" fill-opacity=".22"/>${line("M21 32l8 8 15-16", W, 5.5)}`,
      "oxid-settings": () => `<rect x="6" y="6" width="52" height="52" rx="12" fill="${A}"/>${[[20, 40], [32, 25], [44, 37]].map(([y, x]) => `${line(`M16 ${y}h32`, "#FFFFFF99", 4)}<circle cx="${x}" cy="${y}" r="5.5" fill="${W}"/>`).join("")}`,
      "purge": () => `<path d="M13 20h38l-3.3 32.6A6 6 0 0 1 41.7 58H22.3a6 6 0 0 1-6-5.4z" fill="${A}"/>${line("M26 30l1 18M38 30l-1 18", W, 4)}<path d="M25 13V10a5 5 0 0 1 5-5h4a5 5 0 0 1 5 5v3" fill="none" stroke="${deep}" stroke-width="4"/><rect x="7" y="12" width="50" height="9.5" rx="4.75" fill="${B}" ${S}/>`,
      "rs-du": () => `<circle cx="31" cy="33" r="26" fill="${C}"/><path d="M31 33V7a26 26 0 1 0 22.5 39z" fill="${B}"/><path d="M35 29V5.5A2 2 0 0 1 37.2 3.5 24 24 0 0 1 58.7 26.8a2 2 0 0 1-2 2.2z" fill="${A}" ${S}/>`,
      "rs-shell": () => `<rect x="5" y="9" width="54" height="46" rx="8" fill="${B}"/><path d="M5 20v-3a8 8 0 0 1 8-8h38a8 8 0 0 1 8 8v3z" fill="${A}"/>${line("M16 29l8 7.5-8 7.5", W, 4.5)}${line("M31 45h15", soft, 4.5)}`,
    }[id];
    if (!art) throw new Error("no Fluent icon for " + id);
    const g = (n, ...c) => `<linearGradient id="${n}" x1="0" y1="0" x2="1" y2="1">${c.map((x, i) => `<stop offset="${i / (c.length - 1)}" stop-color="${x}"/>`).join("")}</linearGradient>`;
    return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><defs>
      ${g("a", shade(acc, -16, 0.34), acc, shade(acc, 10, -0.2))}${g("b", acc, shade(acc, 14, -0.42))}${g("c", shade(acc, -20, 0.6), shade(acc, -6, 0.2))}${g("w", "#FFFFFF", mix("#FFFFFF", acc, 0.26))}
      ${g("r", "#FFB067", "#EE6B2A", "#C8431A")}${g("f1", "#6FE3FF", "#22A3F2", "#1273DB")}${g("f2", "#1B7FE3", "#1A4DB8", "#23308F")}${g("u1", "#8FE0FF", "#3DB4F5", "#1583DC")}${g("u2", "#2E9BF0", "#0F6CC9", "#0A4A9A")}${g("u3", "#8DEBFF", "#4CCBF0", "#27A5DB")}${g("g1", "#A9B4C0", "#76818E", "#4E5863")}${g("t1", "#4FE3D2", "#1DB5B4", "#0D8C93")}${g("t2", "#2FB4C4", "#126F86")}${g("m1", "#FF9A4D", "#E65AA0", "#7B5BE0")}${g("m2", "#3A3A42", "#1C1C22")}${g("y1", "#FFE48A", "#FFCB3D", "#F5A81C")}${g("y2", "#F2B02B", "#D9860F")}
      <filter id="s" x="-30%" y="-30%" width="160%" height="170%"><feDropShadow dx="0" dy="1.6" stdDeviation="1.7" flood-color="#0A1A33" flood-opacity=".34"/></filter></defs>${art()}</svg>`;
  }
