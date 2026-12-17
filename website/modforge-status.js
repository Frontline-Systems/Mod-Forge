/*! ModForge Save Cloud status widget. Drop-in: <div data-modforge-status data-api="https://API-HOST"></div>
 *  Reads GET {api}/api/v1/status. Never shows "Operational" unless the service reported it AND the report is fresh.
 *  With no data-api (or an unreachable service) it shows "Coming Soon" / "Offline", never a fake green light. */
(function () {
  var MAX_AGE = 300;
  var LABEL = { operational: "Operational", degraded: "Degraded", offline: "Offline", maintenance: "Maintenance",
    not_configured: "Not configured", capability_unavailable: "Unavailable" };
  function el(tag, cls, text) { var e = document.createElement(tag); if (cls) e.className = cls; if (text != null) e.textContent = text; return e; }
  function render(root, state, detail, caps) {
    root.textContent = "";
    root.setAttribute("data-state", state);
    var head = el("div", "mf-status-head");
    head.appendChild(el("span", "mf-dot mf-" + state));
    head.appendChild(el("strong", null, "ModForge Save Cloud"));
    head.appendChild(el("span", "mf-label", state === "coming_soon" ? "Coming Soon" : (LABEL[state] || state)));
    root.appendChild(head);
    if (detail) root.appendChild(el("p", "mf-detail", detail));
    if (caps) {
      var ul = el("ul", "mf-caps");
      Object.keys(caps).forEach(function (k) { ul.appendChild(el("li", null, k.replace(/_/g, " ") + ": " + (LABEL[caps[k]] || caps[k]))); });
      root.appendChild(ul);
    }
  }
  function load(root) {
    var api = (root.getAttribute("data-api") || "").replace(/\/+$/, "");
    if (!api) return render(root, "coming_soon", "The Save Cloud has not been deployed yet.");
    var ctl = new AbortController(); var t = setTimeout(function () { ctl.abort(); }, 6000);
    fetch(api + "/api/v1/status", { signal: ctl.signal, cache: "no-store" })
      .then(function (r) { if (!r.ok) throw new Error("http"); return r.json(); })
      .then(function (d) {
        var age = Math.floor(Date.now() / 1000) - d.updatedAtUnix;
        if (typeof d.updatedAtUnix !== "number" || Math.abs(age) > MAX_AGE) return render(root, "offline", "Status information is out of date.");
        if (!LABEL[d.overall]) return render(root, "offline", "Unrecognised status response.");
        render(root, d.overall, d.incidents && d.incidents[0] ? d.incidents[0].title : null, d.capabilities);
      })
      .catch(function () { render(root, "offline", "The service could not be reached."); })
      .then(function () { clearTimeout(t); });
  }
  function init() { Array.prototype.forEach.call(document.querySelectorAll("[data-modforge-status]"), function (r) { load(r); setInterval(function () { load(r); }, 60000); }); }
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", init); else init();
})();
