(() => {
  const send = (payload) => {
    if (window.ipc && typeof window.ipc.postMessage === "function") {
      window.ipc.postMessage(JSON.stringify(payload));
    }
  };

  let state = null;
  let findOpen = false;
  let ctxTabId = null;
  let draggedTabId = null;
  let initialFocusDone = false;
  let settingsSection = "appearance";
  let sidebarHideTimer = null;
  const favVersion = new Map();

  const TAB_GROUPS = [
    { name: "Công việc", color: "#5b82ff" },
    { name: "Học tập", color: "#22c58b" },
    { name: "Giải trí", color: "#f45d8b" },
    { name: "Quan trọng", color: "#e69d24" },
  ];

  const MENU_CUSTOM_ITEMS = [
    ["new_tab", "Tab mới"],
    ["new_window", "Cửa sổ mới"],
    ["incognito", "Tab ẩn danh mới"],
    ["reopen", "Mở lại tab vừa đóng"],
    ["history", "Lịch sử duyệt web"],
    ["downloads", "Tệp tải xuống"],
    ["bookmarks", "Dấu trang"],
    ["clear_data", "Xóa dữ liệu duyệt web"],
    ["zoom", "Thanh Thu phóng và Toàn màn hình"],
    ["print", "In trang"],
    ["find", "Tìm trong trang"],
    ["translate", "Dịch trang"],
    ["reader", "Chế độ đọc sạch"],
    ["split", "Chia đôi màn hình"],
    ["view_source", "Xem mã nguồn trang"],
    ["devtools", "Công cụ phát triển"],
    ["theme", "Đổi nhanh nền Đen / Trắng"],
    ["exit", "Thoát trình duyệt"],
  ];

  const TR_LANGS = [
    ["auto", "Tự động"],
    ["en", "Tiếng Anh"],
    ["vi", "Tiếng Việt"],
    ["zh-CN", "Tiếng Trung"],
    ["ja", "Tiếng Nhật"],
    ["ko", "Tiếng Hàn"],
    ["fr", "Tiếng Pháp"],
    ["de", "Tiếng Đức"],
    ["es", "Tiếng Tây Ban Nha"],
    ["ru", "Tiếng Nga"],
    ["th", "Tiếng Thái"],
    ["id", "Tiếng Indonesia"],
  ];

  const INTERNAL_SVG = `<svg class="site-fav-fallback" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="4" y="4" width="16" height="16" rx="4"/><path d="M9 12h6"/></svg>`;

  const tabsContainer = document.getElementById("tabs-container");
  const vtabsContainer = document.getElementById("vtabs-container");
  const vtabsWsName = document.getElementById("vtabs-ws-name");
  const omniboxForm = document.getElementById("omnibox-form");
  const omniboxInput = document.getElementById("omnibox-input");
  const omniBadge = document.getElementById("omni-badge");
  const omniZoomWrap = document.getElementById("omni-zoom-wrap");
  const zoomPillText = document.getElementById("zoom-pill-text");
  const btnHome = document.getElementById("btn-home");
  const btnZoomReset = document.getElementById("btn-zoom-reset");
  const btnPip = document.getElementById("btn-pip");
  const btnReader = document.getElementById("btn-reader");
  const btnShield = document.getElementById("btn-shield");
  const shieldCountEl = document.getElementById("shield-count");
  const btnBookmark = document.getElementById("btn-bookmark");
  const btnDownloads = document.getElementById("btn-downloads");
  const dlDot = document.getElementById("dl-dot");
  const downloadBar = document.getElementById("download-bar");
  const btnSplitView = document.getElementById("btn-split-view");
  const btnTranslate = document.getElementById("btn-translate");
  const bookmarksBar = document.getElementById("bookmarks-bar");
  const findBar = document.getElementById("find-bar");
  const findInput = document.getElementById("find-input");
  const mainBody = document.getElementById("main-body");
  const sidebarZone = document.getElementById("sidebar-zone");
  const workspacesList = document.getElementById("workspaces-list");
  const viewportPrimary = document.getElementById("viewport-primary");
  const splitPane = document.getElementById("split-pane");
  const splitPaneInfo = document.getElementById("split-pane-info");
  const viewportSplit = document.getElementById("viewport-split");
  const internalView = document.getElementById("internal-view");
  const webBackdrop = document.getElementById("web-backdrop");
  const utilityLayer = document.getElementById("utility-layer");
  const tabContextMenu = document.getElementById("tab-context-menu");
  const popoverBackdrop = document.getElementById("popover-backdrop");
  const chromeMenu = document.getElementById("chrome-menu");
  const modalBackdrop = document.getElementById("modal-backdrop");
  const modalCard = document.getElementById("modal-card");
  const toastEl = document.getElementById("velo-toast");
  const userCustomCssEl = document.getElementById("user-custom-css");
  let toastTimer = null;
  let zoomCollapseTimer = null;
  let dlBarAutoHideTimer = null;
  let activeDownloadBanner = null;
  let activeUtilityPage = null;

  function showToast(msg) {
    toastEl.textContent = msg;
    toastEl.classList.add("show");
    if (toastTimer) clearTimeout(toastTimer);
    toastTimer = setTimeout(() => toastEl.classList.remove("show"), 1600);
  }
  window.__veloToast = showToast;

  function stripTrackingUrl(rawUrl) {
    try {
      const u = new URL(rawUrl);
      const trackers = new Set([
        "fbclid", "gclid", "dclid", "msclkid", "yclid",
        "mc_cid", "mc_eid", "igshid", "si", "_hsenc", "_hsmi",
        "ref_src", "ref_url", "spm",
      ]);
      for (const k of Array.from(u.searchParams.keys())) {
        const kl = k.toLowerCase();
        if (kl.startsWith("utm_") || trackers.has(kl)) {
          u.searchParams.delete(k);
        }
      }
      return u.toString();
    } catch {
      return rawUrl;
    }
  }

  function escapeHtml(str) {
    return String(str || "")
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;");
  }

  function formatBytes(bytes) {
    if (!bytes || bytes <= 0) return "Không rõ kích thước";
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
    return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
  }

  function faviconSrc(host) {
    const v = favVersion.get(host) || 0;
    return `/favicon?host=${encodeURIComponent(host)}&v=${v}`;
  }

  function renderFaviconHtml(host, sizeClass = "well") {
    if (!host) {
      return `<span class="site-fav-box ${sizeClass}">${INTERNAL_SVG}</span>`;
    }
    return `
      <span class="site-fav-box ${sizeClass}">
        <img class="site-fav-img" src="${faviconSrc(host)}" data-fav-host="${escapeHtml(host)}" alt="" loading="lazy" />
      </span>`;
  }

  function getActiveTab() {
    if (!state) return null;
    return state.tabs.find((t) => t.id === state.active_tab_id) || state.tabs[0] || null;
  }

  function applyAppearance(s) {
    const theme = s.theme === "light" ? "light" : "dark";
    const style = s.ui_style || "chrome";
    document.documentElement.setAttribute("data-theme", theme);
    document.documentElement.style.setProperty("--radius", `${s.border_radius ?? 10}px`);
    document.documentElement.style.setProperty("--font-size", `${s.font_size ?? 13}px`);
    document.body.classList.toggle("compact", s.density === "compact");
    document.body.classList.toggle("style-onebar", style === "onebar");
    document.body.classList.toggle("vertical-tabs", style === "zen" || s.tab_layout === "vertical");
    document.body.classList.toggle("fullscreen", !!(state && state.is_fullscreen));

    // Sidebar mode: auto_hide | always | hidden
    sidebarZone.classList.toggle("mode-auto", s.sidebar_mode === "auto_hide");
    sidebarZone.classList.toggle("mode-hidden", s.sidebar_mode === "hidden");
    if (s.sidebar_mode !== "auto_hide") {
      sidebarZone.classList.remove("expanded");
    }
    mainBody.classList.toggle("sidebar-right", s.sidebar_position === "right");
    bookmarksBar.classList.toggle("visible", !!s.show_bookmarks_bar);

    // Individual Toolbar Button Customization
    btnHome.classList.toggle("hidden", !s.show_home_btn);
    btnDownloads.classList.toggle("hidden", !s.show_downloads_btn);
    btnSplitView.classList.toggle("hidden", !s.show_split_btn);
    btnTranslate.classList.toggle("hidden", !s.show_translate_btn);

    // Advanced User Custom CSS
    userCustomCssEl.textContent = s.custom_css || "";
  }

  function syncViewportRects() {
    const pRect = viewportPrimary.getBoundingClientRect();
    const payload = {
      cmd: "viewport_rects",
      primary: {
        x: Math.round(pRect.left),
        y: Math.round(pRect.top),
        width: Math.max(0, Math.round(pRect.width)),
        height: Math.max(0, Math.round(pRect.height)),
      },
      split: null,
    };

    if (splitPane.classList.contains("open")) {
      const sRect = viewportSplit.getBoundingClientRect();
      payload.split = {
        x: Math.round(sRect.left),
        y: Math.round(sRect.top),
        width: Math.max(0, Math.round(sRect.width)),
        height: Math.max(0, Math.round(sRect.height)),
      };
    }
    send(payload);
  }

  const ro = new ResizeObserver(() => syncViewportRects());
  ro.observe(viewportPrimary);
  ro.observe(viewportSplit);

  // Auto-hide Left/Right Sidebar Hover Behavior
  sidebarZone.addEventListener("mouseenter", () => {
    if (!state || state.settings.sidebar_mode !== "auto_hide") return;
    if (sidebarHideTimer) {
      clearTimeout(sidebarHideTimer);
      sidebarHideTimer = null;
    }
    sidebarZone.classList.add("expanded");
    requestAnimationFrame(syncViewportRects);
  });

  sidebarZone.addEventListener("mouseleave", () => {
    if (!state || state.settings.sidebar_mode !== "auto_hide") return;
    sidebarHideTimer = setTimeout(() => {
      sidebarZone.classList.remove("expanded");
      requestAnimationFrame(syncViewportRects);
    }, 320);
  });

  function updateSettings(patch) {
    if (!state) return;
    const next = { ...state.settings, ...patch };
    state.settings = next;
    applyAppearance(next);
    send({ cmd: "update_settings", settings: next });
    requestAnimationFrame(syncViewportRects);
  }

  function renderQuickApps() {
    document.querySelectorAll("#quick-apps .app-shortcut").forEach((btn) => {
      btn.innerHTML = renderFaviconHtml(btn.dataset.host, "md");
    });
  }

  function buildTabItemHtml(tab, isVertical) {
    const isActive = tab.id === state.active_tab_id;
    const isSplitPeer = state.split_tab_id === tab.id;
    const classes = [
      "tab-item",
      isActive ? "active" : "",
      isSplitPeer ? "split-peer" : "",
      tab.sleeping ? "sleeping" : "",
      tab.pinned && !isVertical ? "pinned" : "",
    ]
      .filter(Boolean)
      .join(" ");

    const groupBar = tab.group_color
      ? `<span class="tab-group-bar" style="background:${escapeHtml(tab.group_color)}"></span>`
      : "";

    const leading = tab.loading
      ? `<span class="tab-loading-dot"></span>`
      : renderFaviconHtml(tab.host, "well");

    const statusIcons = [
      tab.incognito
        ? `<svg class="tab-status-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M3 11h18"/><circle cx="8" cy="16" r="2.2"/><circle cx="16" cy="16" r="2.2"/></svg>`
        : "",
      tab.muted
        ? `<button type="button" class="tab-mute-btn" data-mute-tab="${tab.id}" title="Bật lại âm thanh tab"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5"/><line x1="23" y1="9" x2="17" y2="15"/><line x1="17" y1="9" x2="23" y2="15"/></svg></button>`
        : "",
      tab.sleeping
        ? `<svg class="tab-status-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M21 12.79A9 9 0 1 1 11.21 3 7 7 0 0 0 21 12.79z"/></svg>`
        : "",
    ].join("");

    if (tab.pinned && !isVertical) {
      return `<div class="${classes}" draggable="true" data-tab-id="${tab.id}" title="${escapeHtml(tab.title)}">${groupBar}${leading}</div>`;
    }

    return `
      <div class="${classes}" draggable="true" data-tab-id="${tab.id}" title="${escapeHtml(tab.title)}">
        ${groupBar}
        ${leading}
        <span class="tab-title">${escapeHtml(tab.title)}</span>
        ${statusIcons}
        <button class="tab-close" data-close-tab="${tab.id}" title="Đóng tab">
          <svg viewBox="0 0 12 12"><path d="M3 3l6 6M9 3l-6 6" stroke="currentColor" stroke-width="1.4" stroke-linecap="round"/></svg>
        </button>
      </div>`;
  }

  function renderTabs() {
    const wsTabs = state.tabs.filter((t) => t.workspace_id === state.active_workspace_id);
    wsTabs.sort((a, b) => Number(b.pinned) - Number(a.pinned));

    tabsContainer.innerHTML = wsTabs.map((t) => buildTabItemHtml(t, false)).join("");
    vtabsContainer.innerHTML = wsTabs.map((t) => buildTabItemHtml(t, true)).join("");

    const activeWs = state.workspaces.find((w) => w.id === state.active_workspace_id);
    vtabsWsName.textContent = activeWs ? activeWs.name : "Tab đang mở";

    const splitTab =
      state.split_tab_id != null ? state.tabs.find((t) => t.id === state.split_tab_id) : null;
    const splitOpen = !!splitTab;
    splitPane.classList.toggle("open", splitOpen);
    btnSplitView.classList.toggle("active", splitOpen);
    if (splitTab) {
      splitPaneInfo.innerHTML = `${renderFaviconHtml(splitTab.host, "well")}<span>${escapeHtml(splitTab.title)}</span>`;
    }
  }

  function renderWorkspaces() {
    workspacesList.innerHTML = state.workspaces
      .map((ws) => {
        const active = ws.id === state.active_workspace_id;
        const count = state.tabs.filter((t) => t.workspace_id === ws.id).length;
        return `
          <button
            class="side-btn ${active ? "ws-active" : ""}"
            data-ws-id="${escapeHtml(ws.id)}"
            title="${escapeHtml(ws.name)} (${count} tab)"
          >
            <span class="ws-swatch"></span>
          </button>`;
      })
      .join("");
  }

  function renderBookmarksBar() {
    bookmarksBar.innerHTML = state.bookmarks
      .map(
        (bm) => `
        <button class="bm-chip" data-open-url="${escapeHtml(bm.url)}" title="${escapeHtml(bm.url)}">
          ${renderFaviconHtml(bm.host, "well")}
          <span>${escapeHtml(bm.title)}</span>
        </button>`
      )
      .join("");
  }

  function renderOmnibox() {
    const active = getActiveTab();
    if (!active) return;

    if (document.activeElement !== omniboxInput) {
      omniboxInput.value = active.url === "velo://newtab" ? "" : active.url;
    }

    const isInternal = active.url.startsWith("velo://");
    btnPip.classList.toggle("hidden", isInternal);
    btnReader.classList.toggle("hidden", isInternal);

    const zoomPct = Math.round((active.zoom || 1) * 100);
    zoomPillText.textContent = `${zoomPct}%`;
    if (zoomPct !== 100) {
      omniZoomWrap.classList.remove("hidden");
    } else if (!omniZoomWrap.classList.contains("expanded")) {
      omniZoomWrap.classList.add("hidden");
    }

    const isBookmarked = state.bookmarks.some((b) => b.url === active.url);
    btnBookmark.classList.toggle("bookmarked", isBookmarked);

    const whitelisted =
      active.host &&
      (state.settings.shield_whitelist || []).some(
        (h) => h.toLowerCase() === active.host.toLowerCase()
      );
    const shieldActive = state.settings.ad_shield && state.settings.ubol_mode !== "off" && !whitelisted;
    btnShield.classList.toggle("off", !shieldActive);
    shieldCountEl.textContent = String(
      isInternal ? state.blocked_count || 0 : active.blocked_on_tab || 0
    );
  }

  function renderStats() {
    if (!state || !state.memory) return;
    const mem = state.memory;

    const setEl = (id, txt) => {
      const el = document.getElementById(id);
      if (el) el.textContent = txt;
    };
    setEl("live-total-ram", `${mem.total_browser_ram_mb} MB`);
    setEl("live-app-ram", `${mem.app_ram_mb} MB`);
    setEl("live-engine-ram", `${mem.engine_ram_mb} MB`);
    setEl("live-engine-procs", `${mem.engine_process_count} tiến trình`);
    setEl("live-sys-ram", `${mem.system_ram_percent}%`);
    setEl(
      "live-sys-sub",
      `${(mem.system_ram_used_mb / 1024).toFixed(1)} / ${(mem.system_ram_total_mb / 1024).toFixed(1)} GB`
    );
    setEl("live-sleep-count", `${state.sleeping_tab_count} tab`);
    setEl("live-blocked-count", String(state.blocked_count || 0));
  }

  function formatClock() {
    return new Date().toLocaleTimeString("vi-VN", { hour: "2-digit", minute: "2-digit" });
  }

  function formatDateLine() {
    return new Date().toLocaleDateString("vi-VN", {
      weekday: "long",
      day: "2-digit",
      month: "2-digit",
      year: "numeric",
    });
  }

  function renderSettingsPaneContent() {
    const s = state.settings;

    if (settingsSection === "appearance") {
      const curStyle = s.ui_style || "chrome";
      const isLight = s.theme === "light";
      return `
        <div class="settings-pane">
          <div class="settings-pane-head">
            <h2>Giao diện</h2>
            <p>Hai nền Tối và Sáng đồng bộ toàn hệ thống, không viền và không hiệu ứng nặng</p>
          </div>

          <div class="setting-block">
            <div class="setting-block-head"><span class="setting-block-title">Chế độ màu</span></div>
            <div class="setting-group">
              <div class="preview-grid two">
                <button type="button" class="preview-card ${!isLight ? "active" : ""}" data-s-set="theme:dark">
                  <div class="mini-win is-dark">
                    <div class="mini-top"><span class="mini-tab"></span><span class="mini-tab dim"></span></div>
                    <div class="mini-bar"><span class="mini-pill"></span></div>
                    <div class="mini-body"><span class="mini-canvas"></span></div>
                  </div>
                  <div class="preview-card-title">Nền Tối</div>
                  <div class="preview-card-sub">Dịu mắt và tương phản chuẩn</div>
                </button>
                <button type="button" class="preview-card ${isLight ? "active" : ""}" data-s-set="theme:light">
                  <div class="mini-win is-light">
                    <div class="mini-top"><span class="mini-tab"></span><span class="mini-tab dim"></span></div>
                    <div class="mini-bar"><span class="mini-pill"></span></div>
                    <div class="mini-body"><span class="mini-canvas"></span></div>
                  </div>
                  <div class="preview-card-title">Nền Sáng</div>
                  <div class="preview-card-sub">Gọn sạch kiểu Chrome sáng</div>
                </button>
              </div>
            </div>
          </div>

          <div class="setting-block">
            <div class="setting-block-head"><span class="setting-block-title">Phong cách khung trình duyệt</span></div>
            <div class="setting-group">
              <div class="preview-grid">
                <button type="button" class="preview-card ${curStyle === "chrome" ? "active" : ""}" data-s-set="ui_style:chrome">
                  <div class="mini-win">
                    <div class="mini-top"><span class="mini-tab"></span><span class="mini-tab dim"></span></div>
                    <div class="mini-bar"><span class="mini-pill"></span></div>
                    <div class="mini-body"><span class="mini-canvas"></span></div>
                  </div>
                  <div class="preview-card-title">Chrome Chuẩn</div>
                  <div class="preview-card-sub">Quen thuộc hai hàng</div>
                </button>
                <button type="button" class="preview-card ${curStyle === "onebar" ? "active" : ""}" data-s-set="ui_style:onebar">
                  <div class="mini-win">
                    <div class="mini-bar" style="height:18px;gap:4px"><span class="mini-pill" style="flex:0 0 46%"></span><span class="mini-pill"></span></div>
                    <div class="mini-body"><span class="mini-canvas"></span></div>
                  </div>
                  <div class="preview-card-title">Một thanh gọn</div>
                  <div class="preview-card-sub">Gộp tab và địa chỉ</div>
                </button>
                <button type="button" class="preview-card ${curStyle === "zen" ? "active" : ""}" data-s-set="ui_style:zen">
                  <div class="mini-win">
                    <div class="mini-bar"><span class="mini-pill"></span></div>
                    <div class="mini-body">
                      <span class="mini-side"><span class="mini-side-line"></span><span class="mini-side-line"></span></span>
                      <span class="mini-canvas"></span>
                    </div>
                  </div>
                  <div class="preview-card-title">Tab dọc</div>
                  <div class="preview-card-sub">Danh sách tab bên trái</div>
                </button>
              </div>
            </div>
          </div>

          <div class="setting-block">
            <div class="setting-block-head"><span class="setting-block-title">Hiển thị chi tiết</span></div>
            <div class="setting-group">
              <div class="setting-row">
                <div class="setting-info">
                  <div class="setting-title">Độ bo tròn góc</div>
                  <div class="setting-desc">Điều chỉnh độ bo cho thẻ, nút bấm và khung nhập liệu</div>
                </div>
                <div style="width:190px;display:flex;align-items:center;gap:10px">
                  <input type="range" min="0" max="16" step="1" value="${s.border_radius}" id="s-radius" class="range-input" />
                  <span class="value-badge" id="s-radius-val">${s.border_radius}px</span>
                </div>
              </div>
              <div class="setting-row">
                <div class="setting-info">
                  <div class="setting-title">Cỡ chữ giao diện</div>
                  <div class="setting-desc">Áp dụng cho thanh tab, thanh địa chỉ và các trang tiện ích</div>
                </div>
                <div class="seg-control">
                  ${[12, 13, 14]
                    .map(
                      (sz) =>
                        `<button type="button" class="${Number(s.font_size) === sz ? "active" : ""}" data-s-num="font_size:${sz}">${sz}px</button>`
                    )
                    .join("")}
                </div>
              </div>
              <div class="setting-row">
                <div class="setting-info">
                  <div class="setting-title">Mật độ thanh công cụ</div>
                  <div class="setting-desc">Chọn Thu gọn để tăng không gian hiển thị trang web</div>
                </div>
                <div class="seg-control">
                  <button type="button" class="${s.density === "comfortable" ? "active" : ""}" data-s-set="density:comfortable">Tiêu chuẩn</button>
                  <button type="button" class="${s.density === "compact" ? "active" : ""}" data-s-set="density:compact">Thu gọn</button>
                </div>
              </div>
            </div>
          </div>
        </div>`;
    }

    if (settingsSection === "layout") {
      return `
        <div class="settings-pane">
          <div class="settings-pane-head">
            <h2>Bố cục và Tùy biến</h2>
            <p>Tùy chỉnh thanh tab, thanh bên tự ẩn, nút thanh công cụ và menu ba chấm</p>
          </div>

          <div class="setting-block">
            <div class="setting-block-head"><span class="setting-block-title">Thanh tab và Thanh bên</span></div>
            <div class="setting-group">
              <div class="setting-row">
                <div class="setting-info">
                  <div class="setting-title">Kiểu thanh tab</div>
                  <div class="setting-desc">Tab ngang quen thuộc kiểu Chrome hoặc tab dọc cạnh bên</div>
                </div>
                <div class="seg-control">
                  <button type="button" class="${s.tab_layout === "horizontal" ? "active" : ""}" data-s-set="tab_layout:horizontal">Tab ngang</button>
                  <button type="button" class="${s.tab_layout === "vertical" ? "active" : ""}" data-s-set="tab_layout:vertical">Tab dọc</button>
                </div>
              </div>
              <div class="setting-row">
                <div class="setting-info">
                  <div class="setting-title">Chế độ thanh bên</div>
                  <div class="setting-desc">Tự ẩn sẽ chỉ hiện thanh bên khi di chuột sát cạnh cửa sổ</div>
                </div>
                <div class="seg-control">
                  <button type="button" class="${s.sidebar_mode === "auto_hide" ? "active" : ""}" data-s-set="sidebar_mode:auto_hide">Tự ẩn</button>
                  <button type="button" class="${s.sidebar_mode === "always" ? "active" : ""}" data-s-set="sidebar_mode:always">Luôn hiện</button>
                  <button type="button" class="${s.sidebar_mode === "hidden" ? "active" : ""}" data-s-set="sidebar_mode:hidden">Tắt</button>
                </div>
              </div>
              <div class="setting-row">
                <div class="setting-info">
                  <div class="setting-title">Vị trí thanh bên</div>
                  <div class="setting-desc">Đặt thanh bên ở cạnh trái hoặc cạnh phải cửa sổ</div>
                </div>
                <div class="seg-control">
                  <button type="button" class="${s.sidebar_position === "left" ? "active" : ""}" data-s-set="sidebar_position:left">Bên trái</button>
                  <button type="button" class="${s.sidebar_position === "right" ? "active" : ""}" data-s-set="sidebar_position:right">Bên phải</button>
                </div>
              </div>
              <div class="setting-row">
                <div class="setting-info">
                  <div class="setting-title">Thanh dấu trang</div>
                  <div class="setting-desc">Hiển thị hàng dấu trang ngay dưới thanh địa chỉ</div>
                </div>
                <label class="switch"><input type="checkbox" ${s.show_bookmarks_bar ? "checked" : ""} data-s-bool="show_bookmarks_bar" /><span class="slider"></span></label>
              </div>
            </div>
          </div>

          <div class="setting-block">
            <div class="setting-block-head"><span class="setting-block-title">Nút trên thanh công cụ</span></div>
            <div class="setting-group">
              <div class="setting-row">
                <div class="setting-title">Nút Trang chủ</div>
                <label class="switch"><input type="checkbox" ${s.show_home_btn ? "checked" : ""} data-s-bool="show_home_btn" /><span class="slider"></span></label>
              </div>
              <div class="setting-row">
                <div class="setting-title">Nút Tải xuống</div>
                <label class="switch"><input type="checkbox" ${s.show_downloads_btn ? "checked" : ""} data-s-bool="show_downloads_btn" /><span class="slider"></span></label>
              </div>
              <div class="setting-row">
                <div class="setting-title">Nút Chia đôi màn hình</div>
                <label class="switch"><input type="checkbox" ${s.show_split_btn ? "checked" : ""} data-s-bool="show_split_btn" /><span class="slider"></span></label>
              </div>
              <div class="setting-row">
                <div class="setting-title">Nút Dịch trang</div>
                <label class="switch"><input type="checkbox" ${s.show_translate_btn ? "checked" : ""} data-s-bool="show_translate_btn" /><span class="slider"></span></label>
              </div>
            </div>
          </div>

          <div class="setting-block">
            <div class="setting-block-head">
              <span class="setting-block-title">Tùy chỉnh menu ba chấm</span>
              <button type="button" class="tiny-btn" data-s-action="reset_menu">Mặc định</button>
            </div>
            <div class="setting-group">
              ${MENU_CUSTOM_ITEMS.map(([id, label]) => {
                const hidden = (s.menu_hidden_items || []).includes(id);
                return `
                  <div class="setting-row">
                    <div class="setting-title">${label}</div>
                    <label class="switch"><input type="checkbox" ${!hidden ? "checked" : ""} data-menu-toggle="${id}" /><span class="slider"></span></label>
                  </div>`;
              }).join("")}
            </div>
          </div>

          <div class="setting-block">
            <div class="setting-block-head"><span class="setting-block-title">CSS tùy biến nâng cao</span></div>
            <div class="setting-group">
              <div class="setting-row col">
                <div class="setting-desc">Nhập CSS tùy chỉnh cho vỏ trình duyệt rồi nhấn Áp dụng</div>
                <textarea id="s-custom-css" class="custom-css-box" placeholder="Ví dụ: .tab-item { max-width: 180px; }">${escapeHtml(s.custom_css || "")}</textarea>
                <div class="row-between">
                  <button type="button" class="action-btn subtle" data-s-action="clear_css">Xóa CSS</button>
                  <button type="button" class="action-btn primary" data-s-action="apply_css">Áp dụng CSS</button>
                </div>
              </div>
            </div>
          </div>
        </div>`;
    }

    if (settingsSection === "shields") {
      const wl = s.shield_whitelist || [];
      const listsLabel =
        (state.ubol_loaded_lists || []).length > 0
          ? state.ubol_loaded_lists.join(", ")
          : "Danh sách lõi Brave";
      return `
        <div class="settings-pane">
          <div class="settings-pane-head">
            <h2>Khiên Brave và uBlock Lite</h2>
            <p>Đang kích hoạt ${(state.ubol_rule_count || 0).toLocaleString("vi-VN")} luật lọc mạng (${escapeHtml(listsLabel)})</p>
          </div>

          <div class="setting-block">
            <div class="setting-block-head"><span class="setting-block-title">Chế độ bảo vệ toàn trình duyệt</span></div>
            <div class="setting-group">
              <div class="setting-row">
                <div class="setting-info">
                  <div class="setting-title">Bật chặn quảng cáo và theo dõi</div>
                  <div class="setting-desc">Đã chặn ${state.blocked_count || 0} yêu cầu trong phiên làm việc này</div>
                </div>
                <label class="switch"><input type="checkbox" ${s.ad_shield ? "checked" : ""} data-s-bool="ad_shield" /><span class="slider"></span></label>
              </div>
              <div class="setting-row">
                <div class="setting-info">
                  <div class="setting-title">Cấp độ lọc uBOL</div>
                  <div class="setting-desc">Cơ bản siêu nhẹ, Tối ưu chuẩn uBlock Lite, Toàn diện thêm lọc popup và cookie</div>
                </div>
                <div class="seg-control">
                  ${[
                    ["off", "Tắt"],
                    ["basic", "Cơ bản"],
                    ["optimal", "Tối ưu"],
                    ["complete", "Toàn diện"],
                  ]
                    .map(
                      ([val, label]) =>
                        `<button type="button" class="${s.ubol_mode === val ? "active" : ""}" data-s-set="ubol_mode:${val}">${label}</button>`
                    )
                    .join("")}
                </div>
              </div>
              <div class="setting-row">
                <div class="setting-info">
                  <div class="setting-title">Nâng cấp HTTPS tự động</div>
                  <div class="setting-desc">Chuyển hướng địa chỉ HTTP công cộng sang kết nối mã hóa HTTPS</div>
                </div>
                <label class="switch"><input type="checkbox" ${s.https_upgrade ? "checked" : ""} data-s-bool="https_upgrade" /><span class="slider"></span></label>
              </div>
              <div class="setting-row">
                <div class="setting-info">
                  <div class="setting-title">Gỡ tham số theo dõi trên liên kết</div>
                  <div class="setting-desc">Tự động làm sạch mã theo dõi utm, fbclid, gclid, si khi điều hướng</div>
                </div>
                <label class="switch"><input type="checkbox" ${s.strip_tracking_params !== false ? "checked" : ""} data-s-bool="strip_tracking_params" /><span class="slider"></span></label>
              </div>
              <div class="setting-row">
                <div class="setting-info">
                  <div class="setting-title">Tự đóng tab tự tải tệp</div>
                  <div class="setting-desc">Tự động đóng trang trống hoặc trang chuyển hướng sau khi bắt đầu tải tệp</div>
                </div>
                <label class="switch"><input type="checkbox" ${s.auto_close_download_tab !== false ? "checked" : ""} data-s-bool="auto_close_download_tab" /><span class="slider"></span></label>
              </div>
            </div>
          </div>

          <div class="setting-block">
            <div class="setting-block-head"><span class="setting-block-title">Bộ quy tắc thành phần</span></div>
            <div class="setting-group">
              <div class="setting-row">
                <div class="setting-info">
                  <div class="setting-title">EasyList và uBlock Filters</div>
                  <div class="setting-desc">Chặn mạng quảng cáo, banner và quảng cáo video</div>
                </div>
                <label class="switch"><input type="checkbox" ${s.ubol_ads ? "checked" : ""} data-s-bool="ubol_ads" /><span class="slider"></span></label>
              </div>
              <div class="setting-row">
                <div class="setting-info">
                  <div class="setting-title">EasyPrivacy</div>
                  <div class="setting-desc">Chặn script theo dõi, phân tích hành vi và telemetry</div>
                </div>
                <label class="switch"><input type="checkbox" ${s.ubol_privacy ? "checked" : ""} data-s-bool="ubol_privacy" /><span class="slider"></span></label>
              </div>
              <div class="setting-row">
                <div class="setting-info">
                  <div class="setting-title">uBOL Badware</div>
                  <div class="setting-desc">Chặn tên miền mã độc, lừa đảo và đào tiền ảo</div>
                </div>
                <label class="switch"><input type="checkbox" ${s.ubol_badware ? "checked" : ""} data-s-bool="ubol_badware" /><span class="slider"></span></label>
              </div>
              <div class="setting-row">
                <div class="setting-info">
                  <div class="setting-title">Bộ lọc Việt Nam (ABPVN)</div>
                  <div class="setting-desc">Chặn quảng cáo trên các trang tin tức và giải trí Việt Nam</div>
                </div>
                <label class="switch"><input type="checkbox" ${s.ubol_vietnam ? "checked" : ""} data-s-bool="ubol_vietnam" /><span class="slider"></span></label>
              </div>
              <div class="setting-row">
                <div class="setting-info">
                  <div class="setting-title">Lọc phiền toái (Cookie, Popup, Social)</div>
                  <div class="setting-desc">Giảm hộp thoại cookie và tiện ích mạng xã hội nặng trang</div>
                </div>
                <label class="switch"><input type="checkbox" ${s.ubol_annoyances ? "checked" : ""} data-s-bool="ubol_annoyances" /><span class="slider"></span></label>
              </div>
            </div>
          </div>

          <div class="setting-block">
            <div class="setting-block-head"><span class="setting-block-title">Trang web ngoại lệ</span></div>
            <div class="setting-group">
              ${
                wl.length === 0
                  ? `<div class="setting-row"><div class="setting-desc">Chưa có trang web ngoại lệ nào</div></div>`
                  : wl
                      .map(
                        (host) => `
                    <div class="setting-row">
                      <div class="list-row-left">
                        ${renderFaviconHtml(host, "well")}
                        <span class="setting-title">${escapeHtml(host)}</span>
                      </div>
                      <button type="button" class="action-btn subtle" data-rm-wl="${escapeHtml(host)}">Bật lại</button>
                    </div>`
                      )
                      .join("")
              }
            </div>
          </div>
        </div>`;
    }

    if (settingsSection === "performance") {
      return `
        <div class="settings-pane">
          <div class="settings-pane-head">
            <h2>Hiệu năng và Máy yếu</h2>
            <p>Tiết kiệm bộ nhớ kiểu Chrome Memory Saver kết hợp Efficiency Mode Windows</p>
          </div>

          <div class="setting-block">
            <div class="setting-block-head"><span class="setting-block-title">Tối ưu RAM và CPU</span></div>
            <div class="setting-group">
              <div class="setting-row">
                <div class="setting-info">
                  <div class="setting-title">Chế độ Siêu nhẹ cho máy yếu</div>
                  <div class="setting-desc">Bật Efficiency Mode của Windows, tạm dừng tab ẩn khi chuyển tab và bật mục tiêu RAM thấp</div>
                </div>
                <label class="switch"><input type="checkbox" ${s.low_pc_mode ? "checked" : ""} data-s-bool="low_pc_mode" /><span class="slider"></span></label>
              </div>
              <div class="setting-row">
                <div class="setting-info">
                  <div class="setting-title">Tự động cắt gọn RAM định kỳ</div>
                  <div class="setting-desc">Giải phóng vùng nhớ thừa định kỳ và khi thu nhỏ cửa sổ</div>
                </div>
                <label class="switch"><input type="checkbox" ${s.auto_trim_ram ? "checked" : ""} data-s-bool="auto_trim_ram" /><span class="slider"></span></label>
              </div>
              <div class="setting-row">
                <div class="setting-info">
                  <div class="setting-title">Giới hạn tab hoạt động cùng lúc</div>
                  <div class="setting-desc">Tự động cho ngủ tab nền cũ nhất khi mở nhiều tab để giữ RAM luôn thấp</div>
                </div>
                <div class="seg-control">
                  ${[1, 2, 3, 4, 0]
                    .map(
                      (c) =>
                        `<button type="button" class="${Number(s.max_live_tabs) === c ? "active" : ""}" data-s-num="max_live_tabs:${c}">${c === 0 ? "Không giới hạn" : `${c} tab`}</button>`
                    )
                    .join("")}
                </div>
              </div>
              <div class="setting-row">
                <div class="setting-info">
                  <div class="setting-title">Tự động ngủ tab nền</div>
                  <div class="setting-desc">Giải phóng WebView của tab nền sau khoảng thời gian không dùng</div>
                </div>
                <div class="seg-control">
                  ${[0, 1, 2, 5, 15]
                    .map(
                      (m) =>
                        `<button type="button" class="${Number(s.auto_sleep_minutes) === m ? "active" : ""}" data-s-num="auto_sleep_minutes:${m}">${m === 0 ? "Tắt" : `${m}p`}</button>`
                    )
                    .join("")}
                </div>
              </div>
              <div class="setting-row">
                <div class="setting-info">
                  <div class="setting-title">Giải phóng RAM ngay</div>
                  <div class="setting-desc">Cho ngủ toàn bộ tab nền và nén bộ nhớ toàn bộ cây tiến trình</div>
                </div>
                <button type="button" class="action-btn primary" data-s-action="sleep_bg">Dọn RAM ngay</button>
              </div>
            </div>
          </div>

          <div class="setting-block">
            <div class="setting-block-head"><span class="setting-block-title">Bộ nhớ đệm biểu tượng web</span></div>
            <div class="setting-group">
              <div class="setting-row">
                <div class="setting-info">
                  <div class="setting-title">Favicon đã nén 24x24 PNG</div>
                  <div class="setting-desc">Đang lưu ${state.favicon_cache_count} biểu tượng (${state.favicon_cache_kb} KB)</div>
                </div>
                <button type="button" class="action-btn subtle" data-s-action="clear_favicons">Làm mới cache</button>
              </div>
            </div>
          </div>
        </div>`;
    }

    if (settingsSection === "search") {
      return `
        <div class="settings-pane">
          <div class="settings-pane-head">
            <h2>Tìm kiếm và Không gian làm việc</h2>
            <p>Cấu hình công cụ tìm kiếm mặc định và danh sách không gian làm việc</p>
          </div>

          <div class="setting-block">
            <div class="setting-block-head"><span class="setting-block-title">Công cụ tìm kiếm mặc định</span></div>
            <div class="setting-group">
              <div class="setting-row">
                <div class="setting-info">
                  <div class="setting-title">Máy tìm kiếm thanh địa chỉ</div>
                  <div class="setting-desc">Áp dụng cho thanh địa chỉ và ô tìm kiếm Trang mới</div>
                </div>
                <div class="seg-control">
                  ${[
                    ["google", "Google"],
                    ["coccoc", "Cốc Cốc"],
                    ["brave", "Brave"],
                    ["duckduckgo", "DDG"],
                    ["bing", "Bing"],
                  ]
                    .map(
                      ([val, label]) =>
                        `<button type="button" class="${s.search_engine === val ? "active" : ""}" data-s-set="search_engine:${val}">${label}</button>`
                    )
                    .join("")}
                </div>
              </div>
            </div>
          </div>

          <div class="setting-block">
            <div class="setting-block-head"><span class="setting-block-title">Không gian làm việc</span></div>
            <div class="setting-group">
              ${state.workspaces
                .map(
                  (ws) => `
                <div class="setting-row">
                  <div class="setting-title">${escapeHtml(ws.name)}</div>
                  ${
                    state.workspaces.length > 1
                      ? `<button type="button" class="action-btn danger" data-del-ws="${escapeHtml(ws.id)}">Xóa</button>`
                      : `<span class="value-badge">Mặc định</span>`
                  }
                </div>`
                )
                .join("")}
            </div>
          </div>
        </div>`;
    }

    return `
      <div class="settings-pane">
        <div class="settings-pane-head">
          <h2>Phím tắt và Dữ liệu</h2>
          <p>Tra cứu phím tắt quen thuộc kiểu Chrome và quản lý dữ liệu duyệt web</p>
        </div>

        <div class="setting-block">
          <div class="setting-block-head"><span class="setting-block-title">Phím tắt trình duyệt</span></div>
          <div class="setting-group">
            <table class="shortcut-table">
              <tr><td>Mở tab mới và tự trỏ thanh địa chỉ</td><td><span class="kbd">Ctrl + T</span></td></tr>
              <tr><td>Mở cửa sổ mới</td><td><span class="kbd">Ctrl + N</span></td></tr>
              <tr><td>Mở tab ẩn danh mới</td><td><span class="kbd">Ctrl + Shift + N</span></td></tr>
              <tr><td>Đóng tab hiện tại</td><td><span class="kbd">Ctrl + W</span></td></tr>
              <tr><td>Khôi phục tab vừa đóng</td><td><span class="kbd">Ctrl + Shift + T</span></td></tr>
              <tr><td>Chuyển tab kế tiếp hoặc trước đó</td><td><span class="kbd">Ctrl + Tab / Shift + Tab</span></td></tr>
              <tr><td>Nhảy nhanh tới tab 1 đến 9</td><td><span class="kbd">Ctrl + 1 .. 9</span></td></tr>
              <tr><td>Chọn thanh địa chỉ</td><td><span class="kbd">Ctrl + L / Alt + D</span></td></tr>
              <tr><td>Sao chép liên kết sạch</td><td><span class="kbd">Ctrl + Shift + C</span></td></tr>
              <tr><td>Bật hoặc ẩn thanh dấu trang</td><td><span class="kbd">Ctrl + Shift + B</span></td></tr>
              <tr><td>Mở Dấu trang</td><td><span class="kbd">Ctrl + Shift + O</span></td></tr>
              <tr><td>Mở Lịch sử hoặc Tệp tải xuống</td><td><span class="kbd">Ctrl + H / Ctrl + J</span></td></tr>
              <tr><td>Xóa dữ liệu duyệt web</td><td><span class="kbd">Ctrl + Shift + Del</span></td></tr>
              <tr><td>Tìm tab và Bảng lệnh nhanh</td><td><span class="kbd">Ctrl + K</span></td></tr>
              <tr><td>Tìm trong trang</td><td><span class="kbd">Ctrl + F</span></td></tr>
              <tr><td>Thu phóng trang web</td><td><span class="kbd">Ctrl + Cuộn / + / - / 0</span></td></tr>
              <tr><td>Toàn màn hình</td><td><span class="kbd">F11</span></td></tr>
              <tr><td>Tải lại hoặc tải lại sạch cache</td><td><span class="kbd">Ctrl + R / Ctrl + Shift + R</span></td></tr>
              <tr><td>Xem mã nguồn trang</td><td><span class="kbd">Ctrl + U</span></td></tr>
              <tr><td>Ghim video nổi, Đọc sạch, Dịch trang</td><td><span class="kbd">Alt + P / R / T</span></td></tr>
              <tr><td>Tắt hoặc bật âm thanh tab</td><td><span class="kbd">Alt + M</span></td></tr>
              <tr><td>Mở liên kết ở tab nền</td><td><span class="kbd">Ctrl + Click / Chuột giữa</span></td></tr>
              <tr><td>Công cụ phát triển</td><td><span class="kbd">F12</span></td></tr>
            </table>
          </div>
        </div>

        <div class="setting-block">
          <div class="setting-block-head"><span class="setting-block-title">Dữ liệu duyệt web</span></div>
          <div class="setting-group">
            <div class="setting-row">
              <div class="setting-info">
                <div class="setting-title">Xóa dữ liệu duyệt web</div>
                <div class="setting-desc">Xóa lịch sử, cookie và bộ nhớ đệm cục bộ</div>
              </div>
              <button type="button" class="action-btn danger" data-s-action="clear_all">Xóa dữ liệu</button>
            </div>
            <div class="setting-row">
              <div class="setting-info">
                <div class="setting-title">Khôi phục cài đặt mặc định</div>
                <div class="setting-desc">Đưa toàn bộ cấu hình về trạng thái ban đầu</div>
              </div>
              <button type="button" class="action-btn subtle" data-s-action="reset_settings">Đặt lại</button>
            </div>
          </div>
        </div>
      </div>`;
  }

  function formatHistoryDay(ts) {
    const d = new Date(ts * 1000);
    const now = new Date();
    const sameDay = (a, b) =>
      a.getFullYear() === b.getFullYear() &&
      a.getMonth() === b.getMonth() &&
      a.getDate() === b.getDate();
    if (sameDay(d, now)) return "Hôm nay";
    const yest = new Date(now);
    yest.setDate(now.getDate() - 1);
    if (sameDay(d, yest)) return "Hôm qua";
    return d.toLocaleDateString("vi-VN", {
      weekday: "long",
      day: "2-digit",
      month: "2-digit",
      year: "numeric",
    });
  }

  function renderUtilityInto(targetEl, pageUrl, isOverlay) {
    if (!state) return;
    const searchIcon = `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round"><circle cx="11" cy="11" r="6.8"/><path d="M19.5 19.5l-3.6-3.6"/></svg>`;
    const closeLayerBtn = isOverlay
      ? `<button type="button" class="icon-btn" data-close-utility="1" title="Đóng (Esc)"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M18 6L6 18M6 6l12 12"/></svg></button>`
      : "";

    targetEl.classList.toggle("settings-mode", pageUrl === "velo://settings");

    if (pageUrl === "velo://settings") {
      const isLight = state.settings.theme === "light";
      const navItems = [
        [
          "appearance",
          "Giao diện",
          `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="9"/><path d="M12 3a9 9 0 0 0 0 18V3z"/></svg>`,
        ],
        [
          "layout",
          "Bố cục và Tùy biến",
          `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="4" width="18" height="16" rx="2"/><line x1="3" y1="9" x2="21" y2="9"/><line x1="9" y1="9" x2="9" y2="20"/></svg>`,
        ],
        [
          "shields",
          "Khiên Brave và uBOL",
          `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z"/></svg>`,
        ],
        [
          "performance",
          "Hiệu năng và Máy yếu",
          `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M12 20V10"/><path d="M18 20V4"/><path d="M6 20v-4"/></svg>`,
        ],
        [
          "search",
          "Tìm kiếm và Không gian",
          `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="11" cy="11" r="7"/><path d="M20 20l-3.5-3.5"/></svg>`,
        ],
        [
          "shortcuts",
          "Phím tắt và Dữ liệu",
          `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="2" y="6" width="20" height="12" rx="2"/><path d="M6 10h.01M10 10h.01M14 10h.01M18 10h.01M8 14h8"/></svg>`,
        ],
      ];
      targetEl.innerHTML = `
        <div class="settings-page">
          <div class="chrome-page-bar">
            <div class="cpb-left">
              <span class="cpb-icon"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9c.26.6.85 1 1.51 1H21a2 2 0 0 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z"/></svg></span>
              <span class="cpb-title">Cài đặt</span>
            </div>
            <div class="cpb-center">
              <div class="cpb-search">
                ${searchIcon}
                <input type="text" id="settings-filter" placeholder="Tìm kiếm cài đặt" />
              </div>
            </div>
            <div class="cpb-right">
              <button type="button" class="action-btn subtle" data-s-set="theme:${isLight ? "dark" : "light"}">${isLight ? "Nền Tối" : "Nền Sáng"}</button>
              ${closeLayerBtn}
            </div>
          </div>
          <div class="settings-body">
            <nav class="settings-nav">
              ${navItems
                .map(
                  ([id, label, svg]) => `
                <button type="button" class="settings-nav-btn ${settingsSection === id ? "active" : ""}" data-settings-sec="${id}">
                  ${svg}
                  <span>${label}</span>
                </button>`
                )
                .join("")}
            </nav>
            <div class="settings-content" id="settings-content">${renderSettingsPaneContent()}</div>
          </div>
        </div>`;

      const sf = targetEl.querySelector("#settings-filter");
      if (sf) {
        sf.addEventListener("input", () => {
          const q = sf.value.trim().toLowerCase();
          targetEl.querySelectorAll(".setting-row, .shortcut-table tr").forEach((r) => {
            r.classList.toggle("hidden", !!q && !r.textContent.toLowerCase().includes(q));
          });
        });
      }
      return;
    }

    const mem = state.memory || {
      app_ram_mb: 0,
      engine_ram_mb: 0,
      total_browser_ram_mb: 0,
      engine_process_count: 0,
      system_ram_used_mb: 0,
      system_ram_total_mb: 1,
      system_ram_percent: 0,
    };

    if (pageUrl === "velo://downloads") {
      const dls = state.downloads || [];
      targetEl.innerHTML = `
        <div class="chrome-page">
          <div class="chrome-page-bar">
            <div class="cpb-left">
              <span class="cpb-icon"><svg viewBox="0 0 24 24" fill="currentColor"><path d="M12 3.25a.75.75 0 0 1 .75.75v9.19l2.72-2.72a.75.75 0 1 1 1.06 1.06l-4 4a.75.75 0 0 1-1.06 0l-4-4a.75.75 0 1 1 1.06-1.06l2.72 2.72V4a.75.75 0 0 1 .75-.75zM4.75 18.5a.75.75 0 0 1 .75-.75h13a.75.75 0 0 1 0 1.5h-13a.75.75 0 0 1-.75-.75z"/></svg></span>
              <span class="cpb-title">Tệp tải xuống</span>
            </div>
            <div class="cpb-center">
              <div class="cpb-search">
                ${searchIcon}
                <input type="text" id="dl-filter" placeholder="Tìm tệp đã tải xuống" />
              </div>
            </div>
            <div class="cpb-right">
              <button class="action-btn danger" id="btn-clear-downloads">Xóa danh sách</button>
              ${closeLayerBtn}
            </div>
          </div>
          <div class="page-container">
            <div class="section-label"><span>Tất cả tệp đã tải</span><span>${dls.length} tệp</span></div>
            <div class="dl-cards" id="dl-list-card">
              ${
                dls.length === 0
                  ? `<div class="list-card"><div class="empty-state">Chưa có tệp tải xuống nào</div></div>`
                  : dls
                      .map((d) => {
                        const st = d.state || "completed";
                        const stLabel =
                          st === "in_progress"
                            ? "Đang tải"
                            : st === "interrupted"
                            ? "Gián đoạn"
                            : formatBytes(d.total_bytes || d.received_bytes);
                        return `
                  <div class="dl-card" data-filter-text="${escapeHtml(((d.filename || "") + " " + (d.path || "")).toLowerCase())}">
                    <span class="dl-card-icon"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"/><polyline points="14 2 14 8 20 8"/></svg></span>
                    <div class="dl-card-body">
                      <div class="dl-card-name">${escapeHtml(d.filename)}</div>
                      <div class="dl-card-path">${escapeHtml(d.path)}</div>
                      <div class="dl-card-meta">${stLabel}</div>
                    </div>
                    <div class="dl-card-actions">
                      <button class="action-btn subtle" data-open-file="${escapeHtml(d.path)}">Mở tệp</button>
                      <button class="action-btn subtle" data-open-dl="${escapeHtml(d.path)}">Thư mục</button>
                    </div>
                  </div>`;
                      })
                      .join("")
              }
            </div>
          </div>
        </div>`;
      const dlFilter = targetEl.querySelector("#dl-filter");
      if (dlFilter) {
        dlFilter.addEventListener("input", () => {
          const q = dlFilter.value.trim().toLowerCase();
          targetEl.querySelectorAll(".dl-card").forEach((r) => {
            r.classList.toggle("hidden", !!q && !r.dataset.filterText.includes(q));
          });
        });
      }
      return;
    }

    if (pageUrl === "velo://bookmarks") {
      targetEl.innerHTML = `
        <div class="chrome-page">
          <div class="chrome-page-bar">
            <div class="cpb-left">
              <span class="cpb-icon"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M12 17.27L18.18 21l-1.64-7.03L22 9.24l-7.19-.61L12 2 9.19 8.63 2 9.24l5.46 4.73L5.82 21z"/></svg></span>
              <span class="cpb-title">Dấu trang</span>
            </div>
            <div class="cpb-center">
              <div class="cpb-search">
                ${searchIcon}
                <input type="text" id="bm-filter" placeholder="Tìm dấu trang đã lưu" />
              </div>
            </div>
            <div class="cpb-right">
              ${closeLayerBtn}
            </div>
          </div>
          <div class="page-container">
            <div class="section-label"><span>Thanh dấu trang</span><span>${state.bookmarks.length} trang</span></div>
            <div class="list-card" id="bm-list-card">
              ${
                state.bookmarks.length === 0
                  ? `<div class="empty-state">Chưa có dấu trang nào</div>`
                  : state.bookmarks
                      .map(
                        (bm) => `
                  <div class="list-row" data-open-url="${escapeHtml(bm.url)}" data-filter-text="${escapeHtml((bm.title + " " + bm.url).toLowerCase())}">
                    <div class="list-row-left">
                      ${renderFaviconHtml(bm.host, "md")}
                      <div class="list-row-main">
                        <div class="list-row-title">${escapeHtml(bm.title)}</div>
                        <div class="list-row-url">${escapeHtml(bm.url)}</div>
                      </div>
                    </div>
                    ${bm.host ? `<span class="domain-chip">${escapeHtml(bm.host.replace(/^www\./, ""))}</span>` : ""}
                    <button class="action-btn danger" data-del-bm="${escapeHtml(bm.id)}">Xóa</button>
                  </div>`
                      )
                      .join("")
              }
            </div>
          </div>
        </div>`;
      const bmFilter = targetEl.querySelector("#bm-filter");
      if (bmFilter) {
        bmFilter.addEventListener("input", () => {
          const q = bmFilter.value.trim().toLowerCase();
          targetEl.querySelectorAll(".list-row").forEach((r) => {
            r.classList.toggle("hidden", !!q && !r.dataset.filterText.includes(q));
          });
        });
      }
      return;
    }

    if (pageUrl === "velo://history") {
      const grouped = new Map();
      for (const h of state.history) {
        const day = formatHistoryDay(h.timestamp);
        if (!grouped.has(day)) grouped.set(day, []);
        grouped.get(day).push(h);
      }

      const historyBlocks =
        state.history.length === 0
          ? `<div class="list-card"><div class="empty-state">Lịch sử duyệt web đang trống</div></div>`
          : Array.from(grouped.entries())
              .map(
                ([day, items]) => `
            <div class="section-label"><span>${escapeHtml(day)}</span><span>${items.length} mục</span></div>
            <div class="list-card">
              ${items
                .map(
                  (h) => `
                <div class="list-row" data-open-url="${escapeHtml(h.url)}" data-filter-text="${escapeHtml(((h.title || "") + " " + h.url).toLowerCase())}">
                  <span class="list-time">${new Date(h.timestamp * 1000).toLocaleTimeString("vi-VN", { hour: "2-digit", minute: "2-digit" })}</span>
                  <div class="list-row-left">
                    ${renderFaviconHtml(h.host, "md")}
                    <div class="list-row-main">
                      <div class="list-row-title">${escapeHtml(h.title || h.url)}</div>
                      <div class="list-row-url">${escapeHtml(h.url)}</div>
                    </div>
                  </div>
                  ${h.host ? `<span class="domain-chip">${escapeHtml(h.host.replace(/^www\./, ""))}</span>` : ""}
                </div>`
                )
                .join("")}
            </div>`
              )
              .join("");

      targetEl.innerHTML = `
        <div class="chrome-page">
          <div class="chrome-page-bar">
            <div class="cpb-left">
              <span class="cpb-icon"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="8.5"/><polyline points="12 7.5 12 12 15 14.5"/></svg></span>
              <span class="cpb-title">Lịch sử</span>
            </div>
            <div class="cpb-center">
              <div class="cpb-search">
                ${searchIcon}
                <input type="text" id="hist-filter" placeholder="Tìm kiếm trong lịch sử" />
              </div>
            </div>
            <div class="cpb-right">
              <button class="action-btn danger" id="btn-clear-history">Xóa lịch sử</button>
              ${closeLayerBtn}
            </div>
          </div>
          <div class="page-container" id="hist-list-card">${historyBlocks}</div>
        </div>`;
      const histFilter = targetEl.querySelector("#hist-filter");
      if (histFilter) {
        histFilter.addEventListener("input", () => {
          const q = histFilter.value.trim().toLowerCase();
          targetEl.querySelectorAll(".list-row").forEach((r) => {
            r.classList.toggle("hidden", !!q && !r.dataset.filterText.includes(q));
          });
        });
      }
      return;
    }

    if (pageUrl === "velo://performance") {
      targetEl.innerHTML = `
        <div class="chrome-page">
          <div class="chrome-page-bar">
            <div class="cpb-left">
              <span class="cpb-icon"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M12 19.5V10"/><path d="M17.5 19.5V5"/><path d="M6.5 19.5v-5"/></svg></span>
              <span class="cpb-title">Hiệu năng</span>
            </div>
            <div class="cpb-center">
              <span class="stat-sub">Đo trực tiếp lõi Rust và tiến trình WebView2</span>
            </div>
            <div class="cpb-right">
              <button class="action-btn primary" id="perf-clean-now">Dọn RAM ngay</button>
              ${closeLayerBtn}
            </div>
          </div>
          <div class="page-container">
            <div class="perf-strip">
              <div class="stat-card">
                <span class="stat-label">Tổng RAM trình duyệt</span>
                <span class="stat-val" id="live-total-ram">${mem.total_browser_ram_mb} MB</span>
                <span class="stat-sub">Lõi Rust <span id="live-app-ram">${mem.app_ram_mb} MB</span></span>
              </div>
              <div class="stat-card">
                <span class="stat-label">Nhân WebView2</span>
                <span class="stat-val" id="live-engine-ram">${mem.engine_ram_mb} MB</span>
                <span class="stat-sub" id="live-engine-procs">${mem.engine_process_count} tiến trình</span>
              </div>
              <div class="stat-card">
                <span class="stat-label">Tab đang ngủ</span>
                <span class="stat-val" id="live-sleep-count">${state.sleeping_tab_count} tab</span>
                <span class="stat-sub">${state.live_webview_count} WebView đang mở</span>
              </div>
              <div class="stat-card">
                <span class="stat-label">Khiên Brave đã chặn</span>
                <span class="stat-val" id="live-blocked-count">${state.blocked_count || 0}</span>
                <span class="stat-sub">${(state.ubol_rule_count || 0).toLocaleString("vi-VN")} luật hoạt động</span>
              </div>
            </div>

            <div class="drawer-card">
              <div class="row-between">
                <div>
                  <div class="card-title">Bộ nhớ hệ thống đang dùng</div>
                  <div class="card-sub" id="live-sys-sub">${(mem.system_ram_used_mb / 1024).toFixed(1)} / ${(mem.system_ram_total_mb / 1024).toFixed(1)} GB</div>
                </div>
                <span class="value-badge" id="live-sys-ram">${mem.system_ram_percent}%</span>
              </div>
              <div class="progress-track">
                <div class="progress-fill" style="width:${Math.min(100, mem.system_ram_percent)}%"></div>
              </div>
            </div>

            <div class="section-label"><span>Các tab đang mở</span><span>${state.tabs.length} tab</span></div>
            <div class="list-card">
              ${state.tabs
                .map(
                  (t) => `
                <div class="list-row" data-activate-tab="${t.id}">
                  <div class="list-row-left">
                    ${renderFaviconHtml(t.host, "md")}
                    <div class="list-row-main">
                      <div class="list-row-title">${escapeHtml(t.title)}</div>
                      <div class="list-row-url">${escapeHtml(t.url)}</div>
                    </div>
                  </div>
                  ${
                    t.id === state.active_tab_id
                      ? `<span class="value-badge">Đang xem</span>`
                      : t.sleeping
                      ? `<span class="value-badge">Đang ngủ</span>`
                      : `<button class="action-btn subtle" data-sleep-tab="${t.id}">Cho ngủ</button>`
                  }
                </div>`
                )
                .join("")}
            </div>
          </div>
        </div>`;
    }
  }

  function renderUtilityLayer() {
    if (!activeUtilityPage || !state) {
      utilityLayer.classList.remove("open", "settings-mode");
      utilityLayer.innerHTML = "";
      return;
    }
    utilityLayer.classList.add("open");
    renderUtilityInto(utilityLayer, activeUtilityPage, true);
  }

  function syncOverlayVisible() {
    const anyOpen =
      popoverBackdrop.classList.contains("open") ||
      modalBackdrop.classList.contains("open") ||
      !!activeUtilityPage;
    send({ cmd: "overlay_visible", visible: anyOpen });
  }

  function openUtilityLayer(pageUrl, section) {
    if (section) settingsSection = section;
    activeUtilityPage = pageUrl;
    closePopover();
    closeModal();
    closeContextMenu();
    renderUtilityLayer();
    syncOverlayVisible();
  }

  function closeUtilityLayer() {
    if (!activeUtilityPage) return;
    activeUtilityPage = null;
    utilityLayer.classList.remove("open", "settings-mode");
    utilityLayer.innerHTML = "";
    syncOverlayVisible();
  }

  function renderInternalPage() {
    const active = getActiveTab();
    if (!active) return;

    const isInternal = active.url.startsWith("velo://");
    internalView.classList.toggle("visible", isInternal);
    internalView.classList.toggle("settings-mode", active.url === "velo://settings");
    internalView.classList.toggle("newtab-mode", active.url === "velo://newtab");
    webBackdrop.classList.toggle("visible", !isInternal);

    if (!isInternal) return;

    if (active.url !== "velo://newtab") {
      renderUtilityInto(internalView, active.url, false);
      return;
    }

    // Clean Chrome Home / New Tab (No stats strip, pure Enter search bar, circular shortcuts)
    const searchIcon = `<svg class="newtab-search-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round"><circle cx="11" cy="11" r="6.8"/><path d="M19.5 19.5l-3.6-3.6"/></svg>`;
    internalView.innerHTML = `
      <div class="newtab-shell">
        <div class="newtab-topbar">
          <div class="chrome-top-links">
            <button type="button" class="nt-link-btn" data-open-utility="velo://bookmarks">Dấu trang</button>
            <button type="button" class="nt-link-btn" data-open-utility="velo://history">Lịch sử</button>
            <button type="button" class="nt-link-btn" data-open-utility="velo://downloads">Tải xuống</button>
            <button type="button" class="nt-link-btn" data-open-utility="velo://settings">Cài đặt</button>
          </div>
        </div>

        <div class="newtab-center">
          <div class="newtab-hero">
            <div class="clock-time" id="velo-clock">${formatClock()}</div>
            <div class="date-pill">${formatDateLine()}</div>
          </div>

          <form class="newtab-search" id="newtab-search-form" autocomplete="off">
            ${searchIcon}
            <input type="text" id="newtab-search-input" placeholder="Tìm kiếm hoặc nhập địa chỉ web" />
          </form>

          <div class="speed-dial-section">
            <div class="speed-dial-grid" id="speed-dial-row">
              ${state.speed_dial
                .map(
                  (sd) => `
                <div class="dial-card" data-open-url="${escapeHtml(sd.url)}">
                  <button class="dial-delete" data-del-sd="${escapeHtml(sd.id)}" title="Xóa lối tắt">×</button>
                  <div class="dial-icon-wrap">
                    ${renderFaviconHtml(sd.host, "lg")}
                  </div>
                  <div class="dial-title">${escapeHtml(sd.title)}</div>
                </div>`
                )
                .join("")}
              <div class="dial-card" id="btn-add-speed-dial">
                <div class="dial-icon-wrap">
                  <svg width="18" height="18" viewBox="0 0 24 24" fill="currentColor"><path d="M11.25 12.75H6a.75.75 0 0 1 0-1.5h5.25V6a.75.75 0 0 1 1.5 0v5.25H18a.75.75 0 0 1 0 1.5h-5.25V18a.75.75 0 0 1-1.5 0v-5.25z"/></svg>
                </div>
                <div class="dial-title">Thêm lối tắt</div>
              </div>
            </div>
          </div>
        </div>
      </div>`;
  }

  function toggleFindBar(force) {
    findOpen = typeof force === "boolean" ? force : !findOpen;
    findBar.classList.toggle("open", findOpen);
    if (findOpen) {
      findInput.focus();
      findInput.select();
    }
    requestAnimationFrame(syncViewportRects);
  }

  let activePopoverKind = null;

  function openPopover(html, rightOffset = 10, kind = "popover", leftOffset = null) {
    closeModal();
    activePopoverKind = kind;
    chromeMenu.onclick = null;
    if (leftOffset != null) {
      chromeMenu.style.right = "auto";
      chromeMenu.style.left = `${leftOffset}px`;
    } else {
      chromeMenu.style.left = "auto";
      chromeMenu.style.right = `${rightOffset}px`;
    }
    chromeMenu.innerHTML = html;
    popoverBackdrop.classList.add("open");
    syncOverlayVisible();
  }

  function closePopover() {
    if (!popoverBackdrop.classList.contains("open")) return;
    activePopoverKind = null;
    chromeMenu.onclick = null;
    popoverBackdrop.classList.remove("open");
    chromeMenu.innerHTML = "";
    syncOverlayVisible();
  }

  function renderDownloadBar() {
    if (!activeDownloadBanner) {
      downloadBar.classList.remove("open");
      downloadBar.innerHTML = "";
      requestAnimationFrame(syncViewportRects);
      return;
    }
    const d = activeDownloadBanner;
    const isDone = d.state === "completed";
    const isErr = d.state === "interrupted";
    const pct =
      d.total_bytes > 0
        ? Math.min(100, Math.round(((d.received_bytes || 0) / d.total_bytes) * 100))
        : isDone
        ? 100
        : 25;

    let statusText = "Đang tải tệp";
    if (isDone) {
      statusText = `Đã tải xong ${formatBytes(d.total_bytes || d.received_bytes)}`;
    } else if (isErr) {
      statusText = "Tải xuống bị gián đoạn";
    } else if (d.total_bytes > 0) {
      statusText = `Đang tải ${formatBytes(d.received_bytes)} / ${formatBytes(d.total_bytes)} (${pct}%)`;
    } else if (d.received_bytes > 0) {
      statusText = `Đang tải ${formatBytes(d.received_bytes)}`;
    }
    if (d.auto_closed) {
      statusText += " (đã tự đóng tab tải)";
    }

    const iconSvg = isDone
      ? `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><polyline points="20 6 9 17 4 12"/></svg>`
      : isErr
      ? `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><circle cx="12" cy="12" r="9"/><line x1="12" y1="8" x2="12" y2="12"/><line x1="12" y1="16" x2="12.01" y2="16"/></svg>`
      : `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="7 10 12 15 17 10"/><line x1="12" y1="15" x2="12" y2="3"/></svg>`;

    downloadBar.innerHTML = `
      <div class="dl-bar-left">
        <span class="dl-bar-icon">${iconSvg}</span>
        <div class="dl-bar-meta">
          <div class="dl-bar-title-row">
            <span class="dl-bar-name">${escapeHtml(d.filename || "Tệp tải xuống")}</span>
            <span class="dl-bar-status">${escapeHtml(statusText)}</span>
          </div>
          ${!isDone && !isErr ? `<div class="dl-bar-track"><div class="dl-bar-fill" style="width:${pct}%"></div></div>` : ""}
        </div>
      </div>
      <div class="dl-bar-actions">
        ${isDone && d.path ? `<button type="button" class="tiny-btn" id="dlb-open-file">Mở tệp</button>` : ""}
        ${d.path ? `<button type="button" class="tiny-btn" id="dlb-open-folder">Mở thư mục</button>` : ""}
        <button type="button" class="tiny-btn" id="dlb-all">Tất cả</button>
        <button type="button" class="icon-btn" id="dlb-close" title="Đóng thông báo">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M18 6L6 18M6 6l12 12"/></svg>
        </button>
      </div>`;

    downloadBar.classList.add("open");
    requestAnimationFrame(syncViewportRects);

    const openFileBtn = document.getElementById("dlb-open-file");
    if (openFileBtn) {
      openFileBtn.onclick = () => send({ cmd: "open_download_file", path: d.path });
    }
    const openFolderBtn = document.getElementById("dlb-open-folder");
    if (openFolderBtn) {
      openFolderBtn.onclick = () => send({ cmd: "open_download_folder", path: d.path });
    }
    document.getElementById("dlb-all").onclick = () => {
      activeDownloadBanner = null;
      renderDownloadBar();
      openUtilityLayer("velo://downloads");
    };
    document.getElementById("dlb-close").onclick = () => {
      activeDownloadBanner = null;
      renderDownloadBar();
    };
  }

  function openDownloadsPopover() {
    if (!state) return;
    dlDot.classList.add("hidden");
    const dls = (state.downloads || []).slice(0, 6);
    openPopover(
      `
      <div class="site-info-head">
        <span class="site-info-icon"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="7 10 12 15 17 10"/><line x1="12" y1="15" x2="12" y2="3"/></svg></span>
        <div style="min-width:0">
          <div class="site-info-title">Tệp tải xuống gần đây</div>
          <div class="site-info-sub">${(state.downloads || []).length} tệp đã lưu lịch sử</div>
        </div>
      </div>
      <div class="cm-sep"></div>
      ${
        dls.length === 0
          ? `<div style="padding:14px 12px;font-size:12px;color:var(--text-muted)">Chưa có tệp tải xuống nào</div>`
          : dls
              .map((d) => {
                const st = d.state || "completed";
                const sub =
                  st === "in_progress"
                    ? `Đang tải ${formatBytes(d.received_bytes)}`
                    : st === "interrupted"
                    ? "Gián đoạn"
                    : formatBytes(d.total_bytes || d.received_bytes);
                return `
                  <div class="dl-pop-item">
                    <div class="dl-pop-info">
                      <div class="dl-pop-name">${escapeHtml(d.filename)}</div>
                      <div class="dl-pop-sub">${sub}</div>
                    </div>
                    <div class="dl-pop-btns">
                      ${st === "completed" ? `<button type="button" class="tiny-btn" data-dlp-file="${escapeHtml(d.path)}">Mở</button>` : ""}
                      <button type="button" class="tiny-btn" data-dlp-dir="${escapeHtml(d.path)}">Thư mục</button>
                    </div>
                  </div>`;
              })
              .join("")
      }
      <div class="cm-sep"></div>
      <button type="button" class="cm-row" data-dlp-all="1">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="7 10 12 15 17 10"/><line x1="12" y1="15" x2="12" y2="3"/></svg>
        <span class="cm-label">Xem toàn bộ tệp tải xuống</span>
        <span class="cm-key">Ctrl+J</span>
      </button>
    `,
      70,
      "downloads"
    );

    chromeMenu.onclick = (e) => {
      const fBtn = e.target.closest("[data-dlp-file]");
      if (fBtn) {
        send({ cmd: "open_download_file", path: fBtn.dataset.dlpFile });
        closePopover();
        return;
      }
      const dBtn = e.target.closest("[data-dlp-dir]");
      if (dBtn) {
        send({ cmd: "open_download_folder", path: dBtn.dataset.dlpDir });
        closePopover();
        return;
      }
      if (e.target.closest("[data-dlp-all]")) {
        openUtilityLayer("velo://downloads");
      }
    };
  }

  function openSiteInfoPopover() {
    if (!state) return;
    const active = getActiveTab();
    if (!active) return;
    const url = active.url || "";
    const isInternal = url.startsWith("velo://");
    const isHttps = url.startsWith("https://");
    const host = active.host || "Velo Browser";
    const zoomPct = Math.round((active.zoom || 1) * 100);
    const secTitle = isInternal
      ? "Trang nội bộ Velo Browser"
      : isHttps
      ? "Kết nối an toàn (HTTPS)"
      : "Kết nối chưa mã hóa (HTTP)";
    const secDesc = isInternal
      ? "Chạy trực tiếp trên lõi trình duyệt cục bộ"
      : isHttps
      ? "Dữ liệu truyền tới " + host + " được mã hóa"
      : "Trang này không dùng HTTPS, tránh nhập mật khẩu";

    const secIcon = isInternal
      ? `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round"><circle cx="12" cy="12" r="9"/><path d="M12 8v4"/><path d="M12 16h.01"/></svg>`
      : isHttps
      ? `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round"><rect x="4" y="11" width="16" height="10" rx="2"/><path d="M8 11V7a4 4 0 0 1 8 0v4"/></svg>`
      : `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round"><path d="M10.29 3.86L1.82 18a2 2 0 0 0 1.71 3h16.94a2 2 0 0 0 1.71-3L13.71 3.86a2 2 0 0 0-3.42 0z"/><line x1="12" y1="9" x2="12" y2="13"/><line x1="12" y1="17" x2="12.01" y2="17"/></svg>`;

    const rect = omniBadge.getBoundingClientRect();
    openPopover(
      `
      <div class="site-info-head">
        <span class="site-info-icon">${secIcon}</span>
        <div style="min-width:0">
          <div class="site-info-title">${escapeHtml(secTitle)}</div>
          <div class="site-info-sub">${escapeHtml(secDesc)}</div>
        </div>
      </div>
      <div class="cm-sep"></div>
      <div class="cm-zoom-row">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><circle cx="11" cy="11" r="7"/><path d="M20 20l-3.5-3.5"/></svg>
        <span class="cm-label">Thu phóng trang</span>
        <div class="cm-zoom-controls">
          <button type="button" class="cm-circle-btn" data-si="zoom_out">−</button>
          <button type="button" class="cm-zoom-val" id="si-zoom-pct" data-si="zoom_reset">${zoomPct}%</button>
          <button type="button" class="cm-circle-btn" data-si="zoom_in">+</button>
        </div>
      </div>
      <div class="cm-sep"></div>
      ${
        !isInternal
          ? `
      <button type="button" class="cm-row" data-si="copy_clean">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><path d="M10 13a5 5 0 0 0 7.54.54l3-3a5 5 0 0 0-7.07-7.07l-1.72 1.71"/><path d="M14 11a5 5 0 0 0-7.54-.54l-3 3a5 5 0 0 0 7.07 7.07l1.71-1.71"/></svg>
        <span class="cm-label">Sao chép liên kết sạch</span>
      </button>
      <button type="button" class="cm-row" data-si="mute">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5"/></svg>
        <span class="cm-label">${active.muted ? "Bật âm thanh tab này" : "Tắt âm thanh tab này"}</span>
        <span class="cm-key">Alt+M</span>
      </button>
      <button type="button" class="cm-row" data-si="shield">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z"/></svg>
        <span class="cm-label">Mở Khiên Brave cho trang này</span>
      </button>`
          : ""
      }
      <button type="button" class="cm-row" data-si="clear_data">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><polyline points="3 6 5 6 21 6"/><path d="M19 6l-1 14a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2L5 6"/></svg>
        <span class="cm-label">Xóa cookie và dữ liệu duyệt web</span>
      </button>
    `,
      10,
      "site_info",
      Math.max(10, Math.round(rect.left))
    );

    chromeMenu.onclick = (e) => {
      const btn = e.target.closest("[data-si]");
      if (!btn) return;
      const act = btn.dataset.si;
      if (act === "zoom_in") { send({ cmd: "zoom", delta: 0.1 }); return; }
      if (act === "zoom_out") { send({ cmd: "zoom", delta: -0.1 }); return; }
      if (act === "zoom_reset") { send({ cmd: "zoom", delta: 0, reset: true }); return; }
      closePopover();
      if (act === "copy_clean") window.__veloCopyCleanUrl();
      if (act === "mute") send({ cmd: "mute_tab", id: active.id });
      if (act === "shield") openShieldPopover();
      if (act === "clear_data") {
        openUtilityLayer("velo://settings", "shortcuts");
      }
    };
  }

  function openModal(html) {
    closePopover();
    modalCard.innerHTML = html;
    modalBackdrop.classList.add("open");
    syncOverlayVisible();
  }

  function closeModal() {
    if (!modalBackdrop.classList.contains("open")) return;
    modalBackdrop.classList.remove("open");
    modalCard.innerHTML = "";
    syncOverlayVisible();
  }

  function openShieldPopover() {
    if (!state) return;
    const active = getActiveTab();
    const host = active && active.host ? active.host : "";
    const whitelisted =
      host &&
      (state.settings.shield_whitelist || []).some(
        (h) => h.toLowerCase() === host.toLowerCase()
      );
    const siteProtected = state.settings.ad_shield && state.settings.ubol_mode !== "off" && !whitelisted;
    const tabBlocked = host ? active.blocked_on_tab || 0 : state.blocked_count || 0;

    openPopover(
      `
      <div class="shield-card-head">
        <div class="shield-head-left">
          ${renderFaviconHtml(host, "md")}
          <div style="min-width:0">
            <div class="shield-card-host">${host ? escapeHtml(host) : "Khiên Brave và uBOL"}</div>
            <div class="shield-card-sub">${siteProtected ? "Đang bảo vệ trang web này" : "Đang tạm tắt khiên"}</div>
          </div>
        </div>
        <label class="switch" title="${host ? "Bật hoặc tắt khiên cho trang này" : "Bật hoặc tắt khiên toàn trình duyệt"}">
          <input type="checkbox" id="sp-toggle" ${siteProtected ? "checked" : ""} />
          <span class="slider"></span>
        </label>
      </div>
      <div class="shield-card-body">
        <div class="shield-metric-row">
          <div>
            <div class="setting-title">Đã chặn trên ${host ? "trang này" : "phiên này"}</div>
            <div class="stat-sub">${(state.ubol_rule_count || 0).toLocaleString("vi-VN")} luật uBOL hoạt động</div>
          </div>
          <span class="shield-big-num">${tabBlocked}</span>
        </div>
        <div>
          <div class="stat-sub" style="margin-bottom:6px">Cấp độ lọc uBlock Origin Lite</div>
          <div class="seg-control" style="display:flex;width:100%" id="sp-ubol-mode">
            ${[
              ["off", "Tắt"],
              ["basic", "Cơ bản"],
              ["optimal", "Tối ưu"],
              ["complete", "Toàn diện"],
            ]
              .map(
                ([v, lbl]) =>
                  `<button type="button" class="${state.settings.ubol_mode === v ? "active" : ""}" data-sp-mode="${v}">${lbl}</button>`
              )
              .join("")}
          </div>
        </div>
        <div class="shield-mini-toggles">
          <div class="shield-mini-row">
            <span>Nâng cấp HTTPS tự động</span>
            <label class="switch"><input type="checkbox" id="sp-https" ${state.settings.https_upgrade ? "checked" : ""} /><span class="slider"></span></label>
          </div>
          <div class="shield-mini-row">
            <span>Gỡ tham số theo dõi URL</span>
            <label class="switch"><input type="checkbox" id="sp-track" ${state.settings.strip_tracking_params !== false ? "checked" : ""} /><span class="slider"></span></label>
          </div>
        </div>
        <button type="button" class="action-btn subtle" id="sp-open-settings">Tùy chỉnh chi tiết bộ lọc</button>
      </div>
    `,
      96,
      "shield"
    );

    document.getElementById("sp-toggle").addEventListener("change", () => {
      if (host) {
        send({ cmd: "toggle_site_shield", host });
      } else {
        updateSettings({ ad_shield: !state.settings.ad_shield });
      }
      closePopover();
    });

    document.getElementById("sp-https").addEventListener("change", (ev) => {
      updateSettings({ https_upgrade: ev.target.checked });
    });

    document.getElementById("sp-track").addEventListener("change", (ev) => {
      updateSettings({ strip_tracking_params: ev.target.checked });
    });

    document.getElementById("sp-ubol-mode").addEventListener("click", (e) => {
      const btn = e.target.closest("[data-sp-mode]");
      if (!btn) return;
      updateSettings({ ubol_mode: btn.dataset.spMode, ad_shield: btn.dataset.spMode !== "off" });
      closePopover();
    });

    document.getElementById("sp-open-settings").addEventListener("click", () => {
      openUtilityLayer("velo://settings", "shields");
    });
  }

  function openMainMenu() {
    if (!state) return;
    const active = getActiveTab();
    const zoomPct = Math.round(((active && active.zoom) || 1) * 100);
    const isLight = state.settings.theme === "light";
    const hidden = new Set(state.settings.menu_hidden_items || []);
    const show = (id) => !hidden.has(id);

    const groups = [
      [
        show("new_tab") && `<button type="button" class="cm-row" data-mm="new_tab"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><rect x="3" y="4" width="18" height="16" rx="2"/><path d="M12 9v6M9 12h6"/></svg><span class="cm-label">Tab mới</span><span class="cm-key">Ctrl+T</span></button>`,
        show("new_window") && `<button type="button" class="cm-row" data-mm="new_window"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><rect x="3" y="5" width="18" height="14" rx="2"/><path d="M3 9h18"/></svg><span class="cm-label">Cửa sổ mới</span><span class="cm-key">Ctrl+N</span></button>`,
        show("incognito") && `<button type="button" class="cm-row" data-mm="incognito"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><path d="M3 11h18"/><path d="M5 11l2-6h10l2 6"/><circle cx="8" cy="16" r="2.2"/><circle cx="16" cy="16" r="2.2"/></svg><span class="cm-label">Tab ẩn danh mới</span><span class="cm-key">Ctrl+Shift+N</span></button>`,
        show("reopen") && `<button type="button" class="cm-row" data-mm="reopen"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><path d="M3 12a9 9 0 1 0 3-6.7L3 8"/><path d="M3 3v5h5"/></svg><span class="cm-label">Mở lại tab vừa đóng</span><span class="cm-key">Ctrl+Shift+T</span></button>`,
      ].filter(Boolean),
      [
        show("history") && `<button type="button" class="cm-row" data-mm="history"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><circle cx="12" cy="12" r="9"/><polyline points="12 7 12 12 15 15"/></svg><span class="cm-label">Lịch sử duyệt web</span><span class="cm-key">Ctrl+H</span></button>`,
        show("downloads") && `<button type="button" class="cm-row" data-mm="downloads"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="7 10 12 15 17 10"/><line x1="12" y1="15" x2="12" y2="3"/></svg><span class="cm-label">Tệp tải xuống</span><span class="cm-key">Ctrl+J</span></button>`,
        show("bookmarks") && `<button type="button" class="cm-row" data-mm="bookmarks"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><polygon points="12 2 15.09 8.26 22 9.27 17 14.14 18.18 21.02 12 17.77 5.82 21.02 7 14.14 2 9.27 8.91 8.26 12 2"/></svg><span class="cm-label">Dấu trang</span><span class="cm-key">Ctrl+Shift+O</span></button>`,
        show("clear_data") && `<button type="button" class="cm-row" data-mm="clear_data"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><polyline points="3 6 5 6 21 6"/><path d="M19 6l-1 14a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2L5 6"/></svg><span class="cm-label">Xóa dữ liệu duyệt web</span><span class="cm-key">Ctrl+Shift+Del</span></button>`,
      ].filter(Boolean),
      [
        show("zoom") && `<div class="cm-zoom-row"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><circle cx="11" cy="11" r="7"/><path d="M20 20l-3.5-3.5"/></svg><span class="cm-label">Thu phóng</span><div class="cm-zoom-controls"><button type="button" class="cm-circle-btn" data-mm="zoom_out" title="Thu nhỏ">−</button><button type="button" class="cm-zoom-val" id="cm-zoom-pct" data-mm="zoom_reset" title="Đặt lại 100%">${zoomPct}%</button><button type="button" class="cm-circle-btn" data-mm="zoom_in" title="Phóng to">+</button><span class="cm-vdiv"></span><button type="button" class="cm-circle-btn" data-mm="fullscreen" title="Toàn màn hình (F11)"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" style="width:13px;height:13px"><path d="M8 3H5a2 2 0 0 0-2 2v3m18 0V5a2 2 0 0 0-2-2h-3m0 18h3a2 2 0 0 0 2-2v-3M3 16v3a2 2 0 0 0 2 2h3"/></svg></button></div></div>`,
      ].filter(Boolean),
      [
        show("print") && `<button type="button" class="cm-row" data-mm="print"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><polyline points="6 9 6 2 18 2 18 9"/><path d="M6 18H4a2 2 0 0 1-2-2v-5a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2v5a2 2 0 0 1-2 2h-2"/><rect x="6" y="14" width="12" height="8"/></svg><span class="cm-label">In trang</span><span class="cm-key">Ctrl+P</span></button>`,
        show("find") && `<button type="button" class="cm-row" data-mm="find"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><circle cx="11" cy="11" r="7"/><path d="M20 20l-3.5-3.5"/></svg><span class="cm-label">Tìm trong trang</span><span class="cm-key">Ctrl+F</span></button>`,
        show("translate") && `<button type="button" class="cm-row" data-mm="translate"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><path d="M5 8l6 6"/><path d="M4 14l6-6 2-3"/><path d="M2 5h12"/><path d="M22 22l-5-10-5 10"/><path d="M14 18h6"/></svg><span class="cm-label">Dịch trang</span><span class="cm-key">Alt+T</span></button>`,
        show("reader") && `<button type="button" class="cm-row" data-mm="reader"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><path d="M4 6h16M4 11h16M4 16h10"/></svg><span class="cm-label">Chế độ đọc sạch</span><span class="cm-key">Alt+R</span></button>`,
        show("split") && `<button type="button" class="cm-row" data-mm="split"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><rect x="3" y="4" width="18" height="16" rx="2"/><line x1="12" y1="4" x2="12" y2="20"/></svg><span class="cm-label">Chia đôi màn hình</span></button>`,
        show("view_source") && `<button type="button" class="cm-row" data-mm="view_source"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><polyline points="16 18 22 12 16 6"/><polyline points="8 6 2 12 8 18"/></svg><span class="cm-label">Xem mã nguồn trang</span><span class="cm-key">Ctrl+U</span></button>`,
        show("devtools") && `<button type="button" class="cm-row" data-mm="devtools"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><rect x="3" y="4" width="18" height="16" rx="2"/><path d="M8 9l3 3-3 3M13 15h3"/></svg><span class="cm-label">Công cụ phát triển</span><span class="cm-key">F12</span></button>`,
      ].filter(Boolean),
      [
        show("theme") && `<button type="button" class="cm-row" data-mm="theme"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><circle cx="12" cy="12" r="5"/><path d="M12 1v2M12 21v2M4.22 4.22l1.42 1.42M18.36 18.36l1.42 1.42M1 12h2M21 12h2"/></svg><span class="cm-label">Đổi sang nền ${isLight ? "Đen" : "Trắng"}</span></button>`,
        `<button type="button" class="cm-row" data-mm="custom_menu"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><line x1="4" y1="7" x2="20" y2="7"/><circle cx="9" cy="7" r="2"/><line x1="4" y1="17" x2="20" y2="17"/><circle cx="15" cy="17" r="2"/></svg><span class="cm-label">Tùy chỉnh menu này</span></button>`,
        `<button type="button" class="cm-row" data-mm="settings"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9c.26.6.85 1 1.51 1H21a2 2 0 0 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z"/></svg><span class="cm-label">Cài đặt</span></button>`,
        show("exit") && `<button type="button" class="cm-row" data-mm="exit"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><path d="M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4"/><polyline points="16 17 21 12 16 7"/><line x1="21" y1="12" x2="9" y2="12"/></svg><span class="cm-label">Thoát trình duyệt</span></button>`,
      ].filter(Boolean),
    ].filter((g) => g.length > 0);

    const html = groups.map((g) => g.join("")).join(`<div class="cm-sep"></div>`);
    openPopover(html, 10, "menu");

    chromeMenu.onclick = (e) => {
      const btn = e.target.closest("[data-mm]");
      if (!btn) return;
      const act = btn.dataset.mm;
      if (act === "zoom_in") { send({ cmd: "zoom", delta: 0.1 }); return; }
      if (act === "zoom_out") { send({ cmd: "zoom", delta: -0.1 }); return; }
      if (act === "zoom_reset") { send({ cmd: "zoom", delta: 0, reset: true }); return; }
      closePopover();
      if (act === "new_tab") send({ cmd: "new_tab" });
      if (act === "new_window") send({ cmd: "new_window" });
      if (act === "incognito") send({ cmd: "new_tab", incognito: true });
      if (act === "reopen") send({ cmd: "reopen_closed_tab" });
      if (act === "history") openUtilityLayer("velo://history");
      if (act === "downloads") openUtilityLayer("velo://downloads");
      if (act === "bookmarks") openUtilityLayer("velo://bookmarks");
      if (act === "clear_data") {
        openUtilityLayer("velo://settings", "shortcuts");
      }
      if (act === "fullscreen") send({ cmd: "toggle_fullscreen" });
      if (act === "print") send({ cmd: "print_page" });
      if (act === "find") toggleFindBar(true);
      if (act === "translate") send({ cmd: "toggle_page_translate" });
      if (act === "reader") send({ cmd: "toggle_reader_mode" });
      if (act === "split") send({ cmd: "toggle_split_view" });
      if (act === "view_source") send({ cmd: "view_source" });
      if (act === "devtools") send({ cmd: "open_devtools" });
      if (act === "theme") updateSettings({ theme: isLight ? "dark" : "light" });
      if (act === "custom_menu") {
        openUtilityLayer("velo://settings", "layout");
      }
      if (act === "settings") openUtilityLayer("velo://settings");
      if (act === "exit") send({ cmd: "window_close" });
    };
  }

  function openTranslateModal() {
    let fromLang = (state && state.settings.translate_source_lang) || "en";
    let toLang = (state && state.settings.translate_target_lang) || "vi";

    const renderOpts = (selected, allowAuto) =>
      TR_LANGS.filter(([c]) => allowAuto || c !== "auto")
        .map(([c, n]) => `<option value="${c}" ${selected === c ? "selected" : ""}>${n}</option>`)
        .join("");

    openModal(`
      <h3>Dịch nhanh</h3>
      <form id="translate-form">
        <div class="row-between" style="gap:8px;margin-bottom:8px">
          <select id="tr-src" class="page-search-input" style="flex:1;width:auto">${renderOpts(fromLang, true)}</select>
          <button type="button" class="action-btn subtle" id="tr-swap" title="Đổi chiều dịch" style="padding:6px 12px">⇄</button>
          <select id="tr-tgt" class="page-search-input" style="flex:1;width:auto">${renderOpts(toLang, false)}</select>
        </div>
        <div class="field">
          <textarea id="tr-input" rows="3" placeholder="Nhập từ hoặc câu cần dịch..." autofocus></textarea>
        </div>
        <div class="modal-actions">
          <button type="button" class="action-btn subtle" id="modal-cancel">Đóng</button>
          <button type="submit" class="action-btn primary">Dịch ngay</button>
        </div>
      </form>
      <div class="translate-out" id="tr-output">Kết quả dịch sẽ hiển thị tại đây</div>
    `);

    const srcEl = document.getElementById("tr-src");
    const tgtEl = document.getElementById("tr-tgt");
    const persistLangs = () => {
      fromLang = srcEl.value;
      toLang = tgtEl.value;
      updateSettings({ translate_source_lang: fromLang, translate_target_lang: toLang });
    };
    srcEl.addEventListener("change", persistLangs);
    tgtEl.addEventListener("change", persistLangs);
    document.getElementById("tr-swap").addEventListener("click", () => {
      const prevSrc = srcEl.value === "auto" ? (tgtEl.value === "vi" ? "en" : "vi") : srcEl.value;
      const prevTgt = tgtEl.value;
      srcEl.value = prevTgt;
      tgtEl.value = prevSrc;
      persistLangs();
    });

    document.getElementById("modal-cancel").addEventListener("click", closeModal);
    document.getElementById("translate-form").addEventListener("submit", (e) => {
      e.preventDefault();
      const text = document.getElementById("tr-input").value.trim();
      if (!text) return;
      document.getElementById("tr-output").textContent = "Đang dịch...";
      send({ cmd: "quick_translate", text, from_lang: fromLang, to_lang: toLang });
    });
  }

  function openQuickCommands() {
    if (!state) return;
    const baseActions = [
      { label: "Mở Tab mới", meta: "Ctrl+T", run: () => send({ cmd: "new_tab" }) },
      { label: "Mở Tab ẩn danh", meta: "Ctrl+Shift+N", run: () => send({ cmd: "new_tab", incognito: true }) },
      { label: "Khôi phục tab vừa đóng", meta: "Ctrl+Shift+T", run: () => send({ cmd: "reopen_closed_tab" }) },
      { label: "Ghim video nổi", meta: "Alt+P", run: () => send({ cmd: "toggle_pip" }) },
      { label: "Bật chế độ đọc sạch", meta: "Alt+R", run: () => send({ cmd: "toggle_reader_mode" }) },
      { label: "Dịch trang", meta: "Alt+T", run: () => send({ cmd: "toggle_page_translate" }) },
      { label: "Bật hoặc tắt Chia đôi màn hình", meta: "Split View", run: () => send({ cmd: "toggle_split_view" }) },
      {
        label: state.settings.theme === "light" ? "Chuyển sang nền Đen" : "Chuyển sang nền Trắng",
        meta: "Giao diện",
        run: () => updateSettings({ theme: state.settings.theme === "light" ? "dark" : "light" }),
      },
      {
        label: state.settings.tab_layout === "vertical" ? "Chuyển sang Tab ngang" : "Chuyển sang Tab dọc",
        meta: "Bố cục",
        run: () => updateSettings({ tab_layout: state.settings.tab_layout === "vertical" ? "horizontal" : "vertical" }),
      },
      { label: "Ngủ tab nền và nén RAM ngay", meta: "Hiệu năng", run: () => send({ cmd: "sleep_background_tabs" }) },
      { label: "Mở Khiên Brave và uBlock Lite", meta: "Cài đặt", run: () => openUtilityLayer("velo://settings", "shields") },
      { label: "Mở Cài đặt", meta: "Cài đặt", run: () => openUtilityLayer("velo://settings") },
    ];

    const tabActions = state.tabs.map((t) => ({
      label: t.title,
      meta: "Chuyển tab",
      run: () => send({ cmd: "activate_tab", id: t.id }),
    }));

    const allItems = [...tabActions, ...baseActions];

    openModal(`
      <h3>Tìm tab và Lệnh nhanh</h3>
      <div class="field">
        <input type="text" id="qcmd-input" placeholder="Tìm tab đang mở hoặc gõ lệnh..." autofocus />
      </div>
      <div class="qcmd-list" id="qcmd-list"></div>
    `);

    const listEl = document.getElementById("qcmd-list");
    const inputEl = document.getElementById("qcmd-input");

    const draw = (q) => {
      const needle = (q || "").trim().toLowerCase();
      const filtered = allItems.filter(
        (it) => it.label.toLowerCase().includes(needle) || it.meta.toLowerCase().includes(needle)
      );
      listEl.innerHTML = filtered
        .slice(0, 14)
        .map(
          (it, idx) => `
          <button type="button" class="qcmd-item" data-qidx="${idx}">
            <span>${escapeHtml(it.label)}</span>
            <span class="qcmd-meta">${escapeHtml(it.meta)}</span>
          </button>`
        )
        .join("");

      listEl.onclick = (e) => {
        const btn = e.target.closest("[data-qidx]");
        if (!btn) return;
        const chosen = filtered[Number(btn.dataset.qidx)];
        closeModal();
        if (chosen) chosen.run();
      };
    };

    draw("");
    inputEl.addEventListener("input", () => draw(inputEl.value));
    inputEl.addEventListener("keydown", (e) => {
      if (e.key === "Enter") {
        const first = listEl.querySelector("[data-qidx]");
        if (first) first.click();
      }
    });
  }

  function closeContextMenu() {
    tabContextMenu.classList.remove("open");
    ctxTabId = null;
  }

  // Rust -> UI Callbacks
  window.__veloFocusOmnibox = () => {
    omniboxInput.focus();
    omniboxInput.select();
  };
  window.__veloOpenFind = () => toggleFindBar(true);
  window.__veloOpenQuickCmd = () => openQuickCommands();
  window.__veloOpenTranslate = () => openTranslateModal();
  window.__veloOpenUtility = (url, sec) => openUtilityLayer(url, sec);
  window.__veloOpenSettingsSection = (sec) => {
    settingsSection = sec;
    if (activeUtilityPage === "velo://settings") {
      renderUtilityLayer();
    } else {
      renderInternalPage();
    }
  };
  window.__veloCopyActiveUrl = () => {
    const active = getActiveTab();
    if (active && active.url && navigator.clipboard) {
      navigator.clipboard.writeText(active.url).then(() => showToast("Đã sao chép liên kết")).catch(() => {});
    }
  };
  window.__veloCopyCleanUrl = () => {
    const active = getActiveTab();
    if (active && active.url && navigator.clipboard) {
      const clean = stripTrackingUrl(active.url);
      navigator.clipboard.writeText(clean).then(() => showToast("Đã sao chép liên kết sạch")).catch(() => {});
    }
  };

  window.__veloZoomNotify = (pct) => {
    zoomPillText.textContent = `${pct}%`;
    omniZoomWrap.classList.remove("hidden");
    omniZoomWrap.classList.add("expanded");
    const active = getActiveTab();
    if (active && active.url.startsWith("velo://")) {
      showToast(`Thu phóng ${pct}%`);
    }
    if (zoomCollapseTimer) clearTimeout(zoomCollapseTimer);
    zoomCollapseTimer = setTimeout(() => {
      if (omniZoomWrap.matches(":hover")) return;
      omniZoomWrap.classList.remove("expanded");
      const cur = getActiveTab();
      const curPct = Math.round(((cur && cur.zoom) || 1) * 100);
      if (curPct === 100) omniZoomWrap.classList.add("hidden");
    }, 2600);
  };

  window.__veloDownloadNotify = (ev) => {
    if (!ev) return;
    dlDot.classList.remove("hidden");
    if (ev.event === "started") {
      activeDownloadBanner = {
        id: ev.id,
        filename: ev.filename,
        path: ev.path,
        total_bytes: ev.total_bytes || 0,
        received_bytes: 0,
        state: "in_progress",
        auto_closed: !!ev.auto_closed,
      };
      if (dlBarAutoHideTimer) clearTimeout(dlBarAutoHideTimer);
      renderDownloadBar();
      return;
    }
    if (ev.event === "progress") {
      if (activeDownloadBanner && activeDownloadBanner.id === ev.id) {
        activeDownloadBanner.received_bytes = ev.received_bytes || 0;
        if (ev.total_bytes > 0) activeDownloadBanner.total_bytes = ev.total_bytes;
        renderDownloadBar();
      }
      return;
    }
    if (ev.event === "finished") {
      const prevAutoClosed =
        activeDownloadBanner && activeDownloadBanner.id === ev.id
          ? activeDownloadBanner.auto_closed
          : false;
      activeDownloadBanner = {
        id: ev.id,
        filename: ev.filename || (activeDownloadBanner && activeDownloadBanner.filename) || "Tệp tải xuống",
        path: ev.path || (activeDownloadBanner && activeDownloadBanner.path) || "",
        total_bytes: ev.total_bytes || ev.received_bytes || 0,
        received_bytes: ev.received_bytes || 0,
        state: ev.state || "completed",
        auto_closed: prevAutoClosed,
      };
      renderDownloadBar();
      if (dlBarAutoHideTimer) clearTimeout(dlBarAutoHideTimer);
      dlBarAutoHideTimer = setTimeout(() => {
        if (!downloadBar.matches(":hover")) {
          activeDownloadBanner = null;
          renderDownloadBar();
        }
      }, 10000);
    }
  };

  window.__veloReceiveState = (nextState) => {
    state = nextState;
    applyAppearance(state.settings);
    renderTabs();
    renderWorkspaces();
    renderBookmarksBar();
    renderOmnibox();
    renderStats();
    renderInternalPage();
    if (activeUtilityPage) renderUtilityLayer();
    if (activePopoverKind === "menu" || activePopoverKind === "site_info") {
      const zEl = document.getElementById("cm-zoom-pct") || document.getElementById("si-zoom-pct");
      const active = getActiveTab();
      if (zEl && active) zEl.textContent = `${Math.round((active.zoom || 1) * 100)}%`;
    }
    requestAnimationFrame(syncViewportRects);

    if (!initialFocusDone) {
      initialFocusDone = true;
      const active = getActiveTab();
      if (active && active.url === "velo://newtab") {
        setTimeout(() => omniboxInput.focus(), 40);
      }
    }
  };

  window.__veloReceiveStats = (stats) => {
    if (!state) return;
    state.memory = stats.memory;
    state.blocked_count = stats.blocked_count;
    state.live_webview_count = stats.live_webview_count;
    state.sleeping_tab_count = stats.sleeping_tab_count;
    const active = getActiveTab();
    if (active && !active.url.startsWith("velo://")) {
      active.blocked_on_tab = stats.active_tab_blocked;
      shieldCountEl.textContent = String(stats.active_tab_blocked || 0);
    } else {
      shieldCountEl.textContent = String(stats.blocked_count || 0);
    }
    renderStats();
  };

  window.__veloFaviconReady = (host) => {
    const nextV = (favVersion.get(host) || 0) + 1;
    favVersion.set(host, nextV);
    const url = faviconSrc(host);
    document.querySelectorAll(`img[data-fav-host="${CSS.escape(host)}"]`).forEach((img) => {
      img.src = url;
    });
  };

  window.__veloTranslateResult = (res) => {
    const out = document.getElementById("tr-output");
    if (out) out.textContent = res.translated || "";
  };

  setInterval(() => {
    if (!state) return;
    const active = getActiveTab();
    if (!active || active.url !== "velo://newtab") return;
    const el = document.getElementById("velo-clock");
    if (el) el.textContent = formatClock();
  }, 30000);

  // Event Listeners
  renderQuickApps();

  document.querySelectorAll(".resize-handle").forEach((el) => {
    el.addEventListener("mousedown", (e) => {
      if (e.button !== 0) return;
      e.preventDefault();
      send({ cmd: "window_resize", direction: el.dataset.dir });
    });
  });

  const dragSpacer = document.getElementById("drag-spacer");
  dragSpacer.addEventListener("mousedown", (e) => {
    if (e.button === 0 && e.detail === 1) send({ cmd: "window_drag" });
  });
  dragSpacer.addEventListener("dblclick", () => send({ cmd: "window_toggle_maximize" }));

  document.getElementById("win-min").addEventListener("click", () => send({ cmd: "window_minimize" }));
  document.getElementById("win-max").addEventListener("click", () => send({ cmd: "window_toggle_maximize" }));
  document.getElementById("win-close").addEventListener("click", () => send({ cmd: "window_close" }));

  document.getElementById("btn-new-tab").addEventListener("click", () => {
    closeUtilityLayer();
    send({ cmd: "new_tab" });
  });
  document.getElementById("btn-vtab-new").addEventListener("click", () => {
    closeUtilityLayer();
    send({ cmd: "new_tab" });
  });
  const btnQuickCmd = document.getElementById("btn-quick-cmd");
  if (btnQuickCmd) btnQuickCmd.addEventListener("click", () => openQuickCommands());
  document.getElementById("btn-main-menu").addEventListener("click", () => {
    if (activePopoverKind === "menu") {
      closePopover();
    } else {
      openMainMenu();
    }
  });

  function handleTabClick(e) {
    const muteBtn = e.target.closest("[data-mute-tab]");
    if (muteBtn) {
      e.stopPropagation();
      send({ cmd: "mute_tab", id: Number(muteBtn.dataset.muteTab) });
      return;
    }
    const closeBtn = e.target.closest("[data-close-tab]");
    if (closeBtn) {
      e.stopPropagation();
      send({ cmd: "close_tab", id: Number(closeBtn.dataset.closeTab) });
      return;
    }
    const tabEl = e.target.closest("[data-tab-id]");
    if (tabEl) {
      closeUtilityLayer();
      send({ cmd: "activate_tab", id: Number(tabEl.dataset.tabId) });
    }
  }

  function handleTabAux(e) {
    if (e.button === 1) {
      const tabEl = e.target.closest("[data-tab-id]");
      if (tabEl) send({ cmd: "close_tab", id: Number(tabEl.dataset.tabId) });
    }
  }

  function handleTabContext(e) {
    const tabEl = e.target.closest("[data-tab-id]");
    if (!tabEl || !state) return;
    e.preventDefault();
    ctxTabId = Number(tabEl.dataset.tabId);
    const tab = state.tabs.find((t) => t.id === ctxTabId);
    if (!tab) return;

    tabContextMenu.innerHTML = `
      <button class="ctx-item" data-ctx="reload">Tải lại tab</button>
      <button class="ctx-item" data-ctx="pin">${tab.pinned ? "Bỏ ghim tab" : "Ghim tab"}</button>
      <button class="ctx-item" data-ctx="mute">${tab.muted ? "Bật âm thanh tab" : "Tắt âm thanh tab"}</button>
      <button class="ctx-item" data-ctx="mute_others">Tắt tiếng các tab khác</button>
      <button class="ctx-item" data-ctx="dup">Nhân đôi tab</button>
      <button class="ctx-item" data-ctx="copy_url">Sao chép liên kết sạch</button>
      ${tab.id !== state.active_tab_id ? `<button class="ctx-item" data-ctx="split">Mở chia đôi màn hình</button>` : ""}
      ${tab.id !== state.active_tab_id ? `<button class="ctx-item" data-ctx="sleep">Ngủ tab giải phóng RAM</button>` : ""}
      <div class="ctx-sep"></div>
      <div class="ctx-groups" title="Nhóm màu cho tab">
        ${TAB_GROUPS.map(
          (g) => `<button type="button" class="ctx-group-dot" data-grp-name="${g.name}" data-grp-color="${g.color}" style="background:${g.color}" title="Nhóm ${g.name}"></button>`
        ).join("")}
        <button type="button" class="tiny-btn" data-grp-clear="1">Bỏ nhóm</button>
      </div>
      <div class="ctx-sep"></div>
      ${state.closed_tab_count > 0 ? `<button class="ctx-item" data-ctx="reopen">Mở lại tab vừa đóng</button>` : ""}
      <button class="ctx-item" data-ctx="close_right">Đóng các tab bên phải</button>
      <button class="ctx-item" data-ctx="close_others">Đóng các tab khác</button>
      <button class="ctx-item danger" data-ctx="close">Đóng tab</button>
    `;
    tabContextMenu.style.left = `${Math.min(e.clientX, window.innerWidth - 220)}px`;
    tabContextMenu.style.top = `${Math.min(e.clientY + 6, window.innerHeight - 340)}px`;
    tabContextMenu.classList.add("open");
  }

  [tabsContainer, vtabsContainer].forEach((c) => {
    c.addEventListener("click", handleTabClick);
    c.addEventListener("auxclick", handleTabAux);
    c.addEventListener("contextmenu", handleTabContext);
    c.addEventListener("dragstart", (e) => {
      const tabEl = e.target.closest("[data-tab-id]");
      if (!tabEl) return;
      draggedTabId = Number(tabEl.dataset.tabId);
      e.dataTransfer.effectAllowed = "move";
    });
    c.addEventListener("dragover", (e) => {
      const tabEl = e.target.closest("[data-tab-id]");
      if (!tabEl || draggedTabId == null) return;
      e.preventDefault();
      c.querySelectorAll(".drag-over").forEach((el) => el.classList.remove("drag-over"));
      tabEl.classList.add("drag-over");
    });
    c.addEventListener("dragleave", (e) => {
      const tabEl = e.target.closest("[data-tab-id]");
      if (tabEl) tabEl.classList.remove("drag-over");
    });
    c.addEventListener("drop", (e) => {
      e.preventDefault();
      c.querySelectorAll(".drag-over").forEach((el) => el.classList.remove("drag-over"));
      const tabEl = e.target.closest("[data-tab-id]");
      if (tabEl && draggedTabId != null) {
        const targetId = Number(tabEl.dataset.tabId);
        if (targetId !== draggedTabId) {
          send({ cmd: "move_tab", from_id: draggedTabId, to_id: targetId });
        }
      }
      draggedTabId = null;
    });
    c.addEventListener("dragend", () => {
      draggedTabId = null;
      c.querySelectorAll(".drag-over").forEach((el) => el.classList.remove("drag-over"));
    });
  });

  tabContextMenu.addEventListener("click", (e) => {
    if (ctxTabId == null) return;
    const grp = e.target.closest("[data-grp-color]");
    if (grp) {
      send({ cmd: "set_tab_group", id: ctxTabId, name: grp.dataset.grpName, color: grp.dataset.grpColor });
      closeContextMenu();
      return;
    }
    if (e.target.closest("[data-grp-clear]")) {
      send({ cmd: "set_tab_group", id: ctxTabId, name: null, color: null });
      closeContextMenu();
      return;
    }
    const item = e.target.closest("[data-ctx]");
    if (!item) return;
    const action = item.dataset.ctx;
    if (action === "reload") send({ cmd: "reload_tab", id: ctxTabId });
    if (action === "pin") send({ cmd: "pin_tab", id: ctxTabId });
    if (action === "mute") send({ cmd: "mute_tab", id: ctxTabId });
    if (action === "mute_others") {
      send({ cmd: "mute_other_tabs", id: ctxTabId });
      showToast("Đã tắt tiếng các tab khác");
    }
    if (action === "dup") send({ cmd: "duplicate_tab", id: ctxTabId });
    if (action === "copy_url" && state) {
      const tab = state.tabs.find((t) => t.id === ctxTabId);
      if (tab && navigator.clipboard) {
        navigator.clipboard.writeText(stripTrackingUrl(tab.url)).then(() => showToast("Đã sao chép liên kết sạch")).catch(() => {});
      }
    }
    if (action === "split") send({ cmd: "toggle_split_view", tab_id: ctxTabId });
    if (action === "sleep") send({ cmd: "sleep_tab", id: ctxTabId });
    if (action === "reopen") send({ cmd: "reopen_closed_tab" });
    if (action === "close_right") send({ cmd: "close_tabs_right", id: ctxTabId });
    if (action === "close_others") send({ cmd: "close_other_tabs", id: ctxTabId });
    if (action === "close") send({ cmd: "close_tab", id: ctxTabId });
    closeContextMenu();
  });

  document.addEventListener("click", (e) => {
    if (!tabContextMenu.contains(e.target)) closeContextMenu();
  });

  // Toolbar
  document.getElementById("btn-back").addEventListener("click", () => { closeUtilityLayer(); send({ cmd: "go_back" }); });
  document.getElementById("btn-forward").addEventListener("click", () => { closeUtilityLayer(); send({ cmd: "go_forward" }); });
  document.getElementById("btn-reload").addEventListener("click", () => { closeUtilityLayer(); send({ cmd: "reload" }); });
  btnHome.addEventListener("click", () => { closeUtilityLayer(); send({ cmd: "go_home" }); });

  omniboxForm.addEventListener("submit", (e) => {
    e.preventDefault();
    closeUtilityLayer();
    send({ cmd: "navigate", input: omniboxInput.value });
    omniboxInput.blur();
  });
  omniboxInput.addEventListener("focus", () => omniboxInput.select());

  // Chrome-style inline domain autocomplete from Speed Dial, Bookmarks, and History (zero airspace overlay)
  omniboxInput.addEventListener("input", (e) => {
    if (!state || e.inputType === "deleteContentBackward" || e.inputType === "deleteContentForward") return;
    const typed = omniboxInput.value;
    if (!typed || typed.length < 2 || typed.includes(" ") || typed.includes("://")) return;
    const lower = typed.toLowerCase();
    const hosts = [
      ...state.speed_dial.map((s) => s.host),
      ...state.bookmarks.map((b) => b.host),
      ...state.history.slice(0, 40).map((h) => h.host),
    ]
      .filter(Boolean)
      .map((h) => h.replace(/^www\./, ""));
    const match = hosts.find((h) => h.toLowerCase().startsWith(lower) && h.length > typed.length);
    if (match) {
      omniboxInput.value = typed + match.slice(typed.length);
      omniboxInput.setSelectionRange(typed.length, omniboxInput.value.length);
    }
  });

  omniBadge.addEventListener("click", () => {
    if (activePopoverKind === "site_info") {
      closePopover();
    } else {
      openSiteInfoPopover();
    }
  });

  btnZoomReset.addEventListener("click", () => {
    omniZoomWrap.classList.toggle("expanded");
    if (zoomCollapseTimer) clearTimeout(zoomCollapseTimer);
  });
  omniZoomWrap.addEventListener("mouseleave", () => {
    if (!omniZoomWrap.classList.contains("expanded")) return;
    if (zoomCollapseTimer) clearTimeout(zoomCollapseTimer);
    zoomCollapseTimer = setTimeout(() => {
      omniZoomWrap.classList.remove("expanded");
      const cur = getActiveTab();
      const curPct = Math.round(((cur && cur.zoom) || 1) * 100);
      if (curPct === 100) omniZoomWrap.classList.add("hidden");
    }, 1100);
  });
  document.getElementById("oz-out").addEventListener("click", () => send({ cmd: "zoom", delta: -0.1 }));
  document.getElementById("oz-in").addEventListener("click", () => send({ cmd: "zoom", delta: 0.1 }));
  document.getElementById("oz-reset").addEventListener("click", () => send({ cmd: "zoom", delta: 0, reset: true }));

  btnPip.addEventListener("click", () => send({ cmd: "toggle_pip" }));
  btnReader.addEventListener("click", () => send({ cmd: "toggle_reader_mode" }));
  btnTranslate.addEventListener("click", () => send({ cmd: "toggle_page_translate" }));
  btnDownloads.addEventListener("click", () => {
    if (activePopoverKind === "downloads") {
      closePopover();
    } else {
      openDownloadsPopover();
    }
  });

  btnShield.addEventListener("click", () => {
    if (activePopoverKind === "shield") {
      closePopover();
    } else {
      openShieldPopover();
    }
  });

  btnBookmark.addEventListener("click", () => send({ cmd: "toggle_bookmark" }));
  btnSplitView.addEventListener("click", () => send({ cmd: "toggle_split_view" }));
  document.getElementById("btn-split-close").addEventListener("click", () => send({ cmd: "close_split_view" }));
  document.getElementById("btn-split-swap").addEventListener("click", () => {
    if (state && state.split_tab_id != null) send({ cmd: "activate_tab", id: state.split_tab_id });
  });

  // Find Bar
  findInput.addEventListener("keydown", (e) => {
    if (e.key === "Enter") {
      e.preventDefault();
      send({ cmd: "find_in_page", query: findInput.value, backwards: e.shiftKey });
    }
  });
  document.getElementById("find-next").addEventListener("click", () => {
    send({ cmd: "find_in_page", query: findInput.value, backwards: false });
  });
  document.getElementById("find-prev").addEventListener("click", () => {
    send({ cmd: "find_in_page", query: findInput.value, backwards: true });
  });
  document.getElementById("find-close").addEventListener("click", () => toggleFindBar(false));

  bookmarksBar.addEventListener("click", (e) => {
    const chip = e.target.closest("[data-open-url]");
    if (chip) {
      closeUtilityLayer();
      send({ cmd: "navigate", input: chip.dataset.openUrl });
    }
  });

  // Sidebar
  workspacesList.addEventListener("click", (e) => {
    const btn = e.target.closest("[data-ws-id]");
    if (btn) send({ cmd: "switch_workspace", id: btn.dataset.wsId });
  });

  document.getElementById("btn-add-workspace").addEventListener("click", () => {
    openModal(`
      <h3>Tạo không gian làm việc</h3>
      <form id="ws-modal-form">
        <div class="field">
          <label>Tên không gian</label>
          <input type="text" id="ws-name" placeholder="Ví dụ: Học tập, Dự án..." required autofocus />
        </div>
        <div class="modal-actions">
          <button type="button" class="action-btn subtle" id="modal-cancel">Hủy</button>
          <button type="submit" class="action-btn primary">Tạo mới</button>
        </div>
      </form>
    `);
    document.getElementById("modal-cancel").addEventListener("click", closeModal);
    document.getElementById("ws-modal-form").addEventListener("submit", (ev) => {
      ev.preventDefault();
      const name = document.getElementById("ws-name").value.trim();
      if (name) send({ cmd: "add_workspace", name, color: "#ffffff" });
      closeModal();
    });
  });

  document.querySelectorAll("#quick-apps .app-shortcut").forEach((btn) => {
    btn.addEventListener("click", () => {
      closeUtilityLayer();
      send({ cmd: "new_tab", url: btn.dataset.url });
    });
  });

  document.getElementById("side-downloads").addEventListener("click", () => openUtilityLayer("velo://downloads"));
  document.getElementById("side-bookmarks").addEventListener("click", () => openUtilityLayer("velo://bookmarks"));
  document.getElementById("side-history").addEventListener("click", () => openUtilityLayer("velo://history"));
  document.getElementById("side-performance").addEventListener("click", () => openUtilityLayer("velo://performance"));
  document.getElementById("side-settings").addEventListener("click", () => openUtilityLayer("velo://settings"));

  // Internal Views & Utility Layer Delegated Events
  [internalView, utilityLayer].forEach((surfaceEl) => {
    surfaceEl.addEventListener("submit", (e) => {
      if (e.target.id === "newtab-search-form") {
        e.preventDefault();
        const input = surfaceEl.querySelector("#newtab-search-input");
        if (input && input.value.trim()) {
          closeUtilityLayer();
          send({ cmd: "navigate", input: input.value.trim() });
        }
      }
    });

    surfaceEl.addEventListener("input", (e) => {
      if (e.target.id === "s-radius") {
        const val = Number(e.target.value);
        document.documentElement.style.setProperty("--radius", `${val}px`);
        const badge = surfaceEl.querySelector("#s-radius-val");
        if (badge) badge.textContent = `${val}px`;
      }
    });

    surfaceEl.addEventListener("change", (e) => {
      if (e.target.id === "s-radius") {
        updateSettings({ border_radius: Number(e.target.value) });
        return;
      }
      const menuId = e.target.dataset && e.target.dataset.menuToggle;
      if (menuId && state) {
        const cur = new Set(state.settings.menu_hidden_items || []);
        if (e.target.checked) cur.delete(menuId);
        else cur.add(menuId);
        updateSettings({ menu_hidden_items: Array.from(cur) });
        return;
      }
      const boolKey = e.target.dataset && e.target.dataset.sBool;
      if (boolKey) updateSettings({ [boolKey]: e.target.checked });
    });

    surfaceEl.addEventListener("click", (e) => {
      if (e.target.closest("[data-close-utility]")) {
        closeUtilityLayer();
        return;
      }

      const openUtil = e.target.closest("[data-open-utility]");
      if (openUtil) {
        openUtilityLayer(openUtil.dataset.openUtility);
        return;
      }

      const secBtn = e.target.closest("[data-settings-sec]");
      if (secBtn) {
        settingsSection = secBtn.dataset.settingsSec;
        if (activeUtilityPage === "velo://settings") renderUtilityLayer();
        else renderInternalPage();
        return;
      }

      const sSet = e.target.closest("[data-s-set]");
      if (sSet) {
        const [k, v] = sSet.dataset.sSet.split(":");
        updateSettings({ [k]: v });
        return;
      }

      const sNum = e.target.closest("[data-s-num]");
      if (sNum) {
        const [k, v] = sNum.dataset.sNum.split(":");
        updateSettings({ [k]: Number(v) });
        return;
      }

      const sAction = e.target.closest("[data-s-action]");
      if (sAction) {
        const act = sAction.dataset.sAction;
        if (act === "sleep_bg") send({ cmd: "sleep_background_tabs" });
        if (act === "clear_favicons") send({ cmd: "clear_favicon_cache" });
        if (act === "clear_all") send({ cmd: "clear_browsing_data" });
        if (act === "reset_menu") updateSettings({ menu_hidden_items: [] });
        if (act === "reset_settings") send({ cmd: "reset_settings" });
        if (act === "apply_css") {
          const box = surfaceEl.querySelector("#s-custom-css");
          if (box) updateSettings({ custom_css: box.value });
        }
        if (act === "clear_css") {
          const box = surfaceEl.querySelector("#s-custom-css");
          if (box) box.value = "";
          updateSettings({ custom_css: "" });
        }
        return;
      }

      const rmWl = e.target.closest("[data-rm-wl]");
      if (rmWl) {
        send({ cmd: "remove_whitelist_host", host: rmWl.dataset.rmWl });
        return;
      }

      const delWs = e.target.closest("[data-del-ws]");
      if (delWs) {
        send({ cmd: "delete_workspace", id: delWs.dataset.delWs });
        return;
      }

      const openFile = e.target.closest("[data-open-file]");
      if (openFile) {
        e.stopPropagation();
        send({ cmd: "open_download_file", path: openFile.dataset.openFile });
        return;
      }

      const openDl = e.target.closest("[data-open-dl]");
      if (openDl) {
        e.stopPropagation();
        send({ cmd: "open_download_folder", path: openDl.dataset.openDl });
        return;
      }

      if (e.target.closest("#btn-clear-downloads")) {
        send({ cmd: "clear_downloads" });
        return;
      }

      const delSd = e.target.closest("[data-del-sd]");
      if (delSd) {
        e.stopPropagation();
        send({ cmd: "delete_speed_dial", id: delSd.dataset.delSd });
        return;
      }

      const delBm = e.target.closest("[data-del-bm]");
      if (delBm) {
        e.stopPropagation();
        send({ cmd: "delete_bookmark", id: delBm.dataset.delBm });
        return;
      }

      const sleepBtn = e.target.closest("[data-sleep-tab]");
      if (sleepBtn) {
        e.stopPropagation();
        send({ cmd: "sleep_tab", id: Number(sleepBtn.dataset.sleepTab) });
        return;
      }

      if (e.target.closest("#btn-clear-history")) {
        send({ cmd: "clear_history" });
        return;
      }

      if (e.target.closest("#perf-clean-now")) {
        send({ cmd: "sleep_background_tabs" });
        return;
      }

      const openSec = e.target.closest("[data-open-sec]");
      if (openSec) {
        openUtilityLayer("velo://settings", openSec.dataset.openSec);
        return;
      }

      const navBtn = e.target.closest("[data-nav]");
      if (navBtn) {
        closeUtilityLayer();
        send({ cmd: "navigate", input: navBtn.dataset.nav });
        return;
      }

      const actTab = e.target.closest("[data-activate-tab]");
      if (actTab) {
        closeUtilityLayer();
        send({ cmd: "activate_tab", id: Number(actTab.dataset.activateTab) });
        return;
      }

      if (e.target.closest("#btn-add-speed-dial")) {
        openModal(`
          <h3>Thêm lối tắt mới</h3>
          <form id="sd-modal-form">
            <div class="field">
              <label>Tên hiển thị</label>
              <input type="text" id="sd-title" placeholder="Ví dụ: Notion, Shopee..." required autofocus />
            </div>
            <div class="field" style="margin-top:10px">
              <label>Địa chỉ trang web</label>
              <input type="text" id="sd-url" placeholder="https://example.com" required />
            </div>
            <div class="modal-actions">
              <button type="button" class="action-btn subtle" id="modal-cancel">Hủy</button>
              <button type="submit" class="action-btn primary">Thêm lối tắt</button>
            </div>
          </form>
        `);
        document.getElementById("modal-cancel").addEventListener("click", closeModal);
        document.getElementById("sd-modal-form").addEventListener("submit", (ev) => {
          ev.preventDefault();
          const title = document.getElementById("sd-title").value.trim();
          const url = document.getElementById("sd-url").value.trim();
          if (url) send({ cmd: "add_speed_dial", title, url });
          closeModal();
        });
        return;
      }

      const openUrl = e.target.closest("[data-open-url]");
      if (openUrl) {
        closeUtilityLayer();
        send({ cmd: "navigate", input: openUrl.dataset.openUrl });
      }
    });
  });

  modalBackdrop.addEventListener("click", (e) => {
    if (e.target === modalBackdrop) closeModal();
  });

  popoverBackdrop.addEventListener("click", (e) => {
    if (e.target === popoverBackdrop) closePopover();
  });

  // Ctrl + Wheel Zoom inside Shell UI as well
  window.addEventListener(
    "wheel",
    (e) => {
      if (!e.ctrlKey) return;
      e.preventDefault();
      send({ cmd: "zoom", delta: e.deltaY < 0 ? 0.1 : -0.1 });
    },
    { passive: false }
  );

  // Keyboard Shortcuts (Chrome & Brave full parity)
  document.addEventListener("keydown", (e) => {
    const k = e.key.toLowerCase();
    if (e.ctrlKey && e.key === "Tab") {
      e.preventDefault();
      send({ cmd: "switch_tab_offset", delta: e.shiftKey ? -1 : 1 });
    } else if (e.ctrlKey && !e.altKey && !e.shiftKey && e.key >= "1" && e.key <= "9") {
      e.preventDefault();
      send({ cmd: "activate_tab_index", index: Number(e.key) });
    } else if (e.ctrlKey && e.shiftKey && k === "t") {
      e.preventDefault();
      send({ cmd: "reopen_closed_tab" });
    } else if (e.ctrlKey && e.shiftKey && k === "n") {
      e.preventDefault();
      send({ cmd: "new_tab", incognito: true });
    } else if (e.ctrlKey && e.shiftKey && k === "b") {
      e.preventDefault();
      if (state) updateSettings({ show_bookmarks_bar: !state.settings.show_bookmarks_bar });
    } else if (e.ctrlKey && e.shiftKey && k === "c") {
      e.preventDefault();
      window.__veloCopyCleanUrl();
    } else if (e.ctrlKey && e.shiftKey && k === "o") {
      e.preventDefault();
      openUtilityLayer("velo://bookmarks");
    } else if (e.ctrlKey && e.shiftKey && (k === "delete" || k === "backspace")) {
      e.preventDefault();
      openUtilityLayer("velo://settings", "shortcuts");
    } else if (e.ctrlKey && e.shiftKey && k === "r") {
      e.preventDefault();
      send({ cmd: "hard_reload" });
    } else if (e.ctrlKey && !e.shiftKey && k === "n") {
      e.preventDefault();
      send({ cmd: "new_window" });
    } else if (e.ctrlKey && !e.shiftKey && k === "u") {
      e.preventDefault();
      send({ cmd: "view_source" });
    } else if (e.ctrlKey && k === "t") {
      e.preventDefault();
      closeUtilityLayer();
      send({ cmd: "new_tab" });
    } else if (e.ctrlKey && k === "w") {
      e.preventDefault();
      if (state) send({ cmd: "close_tab", id: state.active_tab_id });
    } else if ((e.ctrlKey && k === "l") || (e.altKey && k === "d") || e.key === "F6") {
      e.preventDefault();
      window.__veloFocusOmnibox();
    } else if (e.ctrlKey && k === "k") {
      e.preventDefault();
      openQuickCommands();
    } else if (e.ctrlKey && k === "f") {
      e.preventDefault();
      toggleFindBar(true);
    } else if (e.ctrlKey && k === "h") {
      e.preventDefault();
      openUtilityLayer("velo://history");
    } else if (e.ctrlKey && k === "j") {
      e.preventDefault();
      openUtilityLayer("velo://downloads");
    } else if ((e.ctrlKey && k === "r") || e.key === "F5") {
      e.preventDefault();
      send({ cmd: "reload" });
    } else if (e.ctrlKey && k === "d") {
      e.preventDefault();
      send({ cmd: "toggle_bookmark" });
    } else if (e.ctrlKey && k === "p") {
      e.preventDefault();
      send({ cmd: "print_page" });
    } else if (e.altKey && e.key === "ArrowLeft") {
      e.preventDefault();
      send({ cmd: "go_back" });
    } else if (e.altKey && e.key === "ArrowRight") {
      e.preventDefault();
      send({ cmd: "go_forward" });
    } else if (e.altKey && k === "m") {
      e.preventDefault();
      if (state) send({ cmd: "mute_tab", id: state.active_tab_id });
    } else if (e.altKey && k === "p") {
      e.preventDefault();
      send({ cmd: "toggle_pip" });
    } else if (e.altKey && k === "r") {
      e.preventDefault();
      send({ cmd: "toggle_reader_mode" });
    } else if (e.altKey && k === "t") {
      e.preventDefault();
      send({ cmd: "toggle_page_translate" });
    } else if (e.ctrlKey && (e.key === "=" || e.key === "+")) {
      e.preventDefault();
      send({ cmd: "zoom", delta: 0.1 });
    } else if (e.ctrlKey && e.key === "-") {
      e.preventDefault();
      send({ cmd: "zoom", delta: -0.1 });
    } else if (e.ctrlKey && e.key === "0") {
      e.preventDefault();
      send({ cmd: "zoom", delta: 0, reset: true });
    } else if (e.key === "F11") {
      e.preventDefault();
      send({ cmd: "toggle_fullscreen" });
    } else if (e.key === "F12") {
      e.preventDefault();
      send({ cmd: "open_devtools" });
    } else if (e.key === "Escape") {
      if (popoverBackdrop.classList.contains("open")) {
        closePopover();
      } else if (modalBackdrop.classList.contains("open")) {
        closeModal();
      } else if (tabContextMenu.classList.contains("open")) {
        closeContextMenu();
      } else if (activeUtilityPage) {
        closeUtilityLayer();
      } else if (findOpen) {
        toggleFindBar(false);
      }
    }
  });

  send({ cmd: "ready" });
  requestAnimationFrame(syncViewportRects);
})();
