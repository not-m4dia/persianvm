/* ═══════════════════════════════════════════════════════════════════════════
   PersianVM 0.2.0 — WebView frontend
   ارتباط با بک‌اند از طریق POST /api (بدون هیچ وابستگی خارجی)
   ═══════════════════════════════════════════════════════════════════════════ */
'use strict';

/* ─────────────────────────── ابزارهای پایه ─────────────────────────── */

const $ = (sel, root = document) => root.querySelector(sel);
const $$ = (sel, root = document) => Array.from(root.querySelectorAll(sel));

function escapeHtml(value) {
  return String(value ?? '')
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&#39;');
}

const ICONS = {
  dashboard: '<rect x="3" y="3" width="7" height="7" rx="1.5"/><rect x="14" y="3" width="7" height="7" rx="1.5"/><rect x="3" y="14" width="7" height="7" rx="1.5"/><rect x="14" y="14" width="7" height="7" rx="1.5"/>',
  monitor: '<rect x="2" y="4" width="20" height="13" rx="2"/><path d="M8 21h8M12 17v4"/>',
  disk: '<ellipse cx="12" cy="5.5" rx="8" ry="3"/><path d="M4 5.5v13c0 1.7 3.6 3 8 3s8-1.3 8-3v-13"/><path d="M4 12c0 1.7 3.6 3 8 3s8-1.3 8-3"/>',
  settings: '<circle cx="12" cy="12" r="3.2"/><path d="M12 2.8v3M12 18.2v3M4.4 7l2.6 1.5M17 15.5l2.6 1.5M4.4 17l2.6-1.5M17 8.5l2.6-1.5"/>',
  info: '<circle cx="12" cy="12" r="9"/><path d="M12 8h.01M12 11.5v5"/>',
  plus: '<path d="M12 5v14M5 12h14"/>',
  play: '<path d="M7 5l12 7-12 7z"/>',
  pause: '<rect x="6" y="5" width="4" height="14" rx="1"/><rect x="14" y="5" width="4" height="14" rx="1"/>',
  stop: '<rect x="6" y="6" width="12" height="12" rx="2"/>',
  reset: '<path d="M20.5 12a8.5 8.5 0 1 1-2.6-6.1"/><path d="M20.5 3.5v6h-6"/>',
  trash: '<path d="M4 7h16M9 7V5a1 1 0 0 1 1-1h4a1 1 0 0 1 1 1v2M6 7l1 13a2 2 0 0 0 2 2h6a2 2 0 0 0 2-2l1-13M10 11v6M14 11v6"/>',
  edit: '<path d="M12.5 20.5H21"/><path d="M16.6 3.6a2.1 2.1 0 0 1 3 3L7.5 18.7l-4 1 1-4z"/>',
  download: '<path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4M7 10l5 5 5-5M12 15V3"/>',
  refresh: '<path d="M3.5 12a8.5 8.5 0 1 1 2.6 6.1"/><path d="M3.5 20.5v-6h6"/>',
  sun: '<circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4"/>',
  moon: '<path d="M21 12.8A9 9 0 1 1 11.2 3a7 7 0 0 0 9.8 9.8z"/>',
  check: '<path d="M4 12.5l5 5L20 6.5"/>',
  x: '<path d="M6 6l12 12M18 6L6 18"/>',
  alert: '<path d="M12 4L2.8 19.2h18.4z"/><path d="M12 9.5v4M12 16.5h.01"/>',
  external: '<path d="M15 3h6v6M10 14L21 3"/><path d="M21 14v5a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5"/>',
  folder: '<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>',
  camera: '<path d="M4 8h3l2-3h6l2 3h3a1 1 0 0 1 1 1v10a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V9a1 1 0 0 1 1-1z"/><circle cx="12" cy="13.5" r="3.5"/>',
  cpu: '<rect x="5" y="5" width="14" height="14" rx="2"/><rect x="9.5" y="9.5" width="5" height="5"/><path d="M9 2v3M15 2v3M9 19v3M15 19v3M2 9h3M2 15h3M19 9h3M19 15h3"/>',
  memory: '<rect x="3" y="7" width="18" height="8" rx="1.5"/><path d="M6 15v3M10 15v3M14 15v3M18 15v3M7.5 10.5h.01M12 10.5h.01M16.5 10.5h.01"/>',
  list: '<path d="M8 6h13M8 12h13M8 18h13M3.5 6h.01M3.5 12h.01M3.5 18h.01"/>',
  disc: '<circle cx="12" cy="12" r="9"/><circle cx="12" cy="12" r="2.5"/>',
  globe: '<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3c2.8 3 2.8 15 0 18M12 3c-2.8 3-2.8 15 0 18"/>',
  menu: '<path d="M4 7h16M4 12h16M4 17h16"/>',
};

function icon(name) {
  return `<svg viewBox="0 0 24 24" xmlns="http://www.w3.org/2000/svg">${ICONS[name] || ICONS.info}</svg>`;
}

function hydrateIcons(root = document) {
  $$('[data-icon]', root).forEach((el) => {
    el.innerHTML = icon(el.dataset.icon);
  });
}

function fmtBytes(bytes) {
  const n = Number(bytes) || 0;
  if (n >= 1024 ** 3) return (n / 1024 ** 3).toFixed(1) + ' GB';
  if (n >= 1024 ** 2) return (n / 1024 ** 2).toFixed(1) + ' MB';
  if (n >= 1024) return (n / 1024).toFixed(1) + ' KB';
  return n + ' B';
}

function fmtRam(mb) {
  return mb >= 1024 ? (mb / 1024) + ' GB' : mb + ' MB';
}

function fmtDate(unixSeconds) {
  if (!unixSeconds) return '—';
  try {
    return new Date(unixSeconds * 1000).toLocaleString('fa-IR');
  } catch {
    return String(unixSeconds);
  }
}

/* ─────────────────────────── ارتباط با بک‌اند ─────────────────────────── */

async function apiRaw(cmd, payload = {}) {
  const res = await fetch('/api', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ cmd, ...payload }),
  });
  if (!res.ok) throw new Error('HTTP ' + res.status);
  return res.json();
}

async function api(cmd, payload = {}) {
  const json = await apiRaw(cmd, payload);
  if (!json.ok) throw new Error(json.error || 'خطای نامشخص');
  return json.data ?? json;
}

/* ─── انتخابگر فایل بومی (اندروید) + آپلود به کتابخانه ─── */

// یک input[type=file] موقت را باز می‌کند؛ در اندروید همین کار،
// WebChromeClient.onShowFileChooser در MainActivity را راه می‌اندازد.
function pickLocalFile(accept) {
  return new Promise((resolve) => {
    const input = document.createElement('input');
    input.type = 'file';
    if (accept) input.accept = accept;
    input.className = 'ghost-file-input';
    let done = false;
    let fallbackTimer = 0;
    const finish = (value) => {
      if (done) return;
      done = true;
      clearTimeout(fallbackTimer);
      window.removeEventListener('focus', onFocus, true);
      input.remove();
      resolve(value);
    };
    input.addEventListener('change', () => {
      const file = input.files && input.files[0];
      // تأخیر کوتاه تا انتخاب فایل قبل از برگشتن فوکوسِ پنجره ثبت شود
      setTimeout(() => finish(file || null), 120);
    });
    const onFocus = () => {
      // اگر پنجرهٔ انتخاب بدون انتخاب فایل بسته شود، اینجا لغو می‌کنیم
      setTimeout(() => {
        if (!input.files || !input.files.length) finish(null);
      }, 800);
    };
    window.addEventListener('focus', onFocus, true);
    document.body.appendChild(input);
    input.click();
    fallbackTimer = setTimeout(() => finish(null), 10 * 60 * 1000);
  });
}

// نوار پیشرفت شناور برای فایل‌های بزرگ (ISO چند صد مگابایتی)
function showUploadPanel(name) {
  const el = document.createElement('div');
  el.className = 'upload-panel';
  el.innerHTML = `
    <div class="upload-title">در حال افزودن «${escapeHtml(name)}» به کتابخانه…</div>
    <div class="progress"><div class="progress-fill" style="width:0%"></div></div>`;
  document.body.appendChild(el);
  const fill = $('.progress-fill', el);
  return {
    set(pct) { if (fill) fill.style.width = Math.round(pct * 100) + '%'; },
    done() { el.remove(); },
  };
}

function uploadImageXHR(file) {
  const safe = (file.name || 'image')
    .replace(/[^A-Za-z0-9._-]/g, '_')
    .replace(/^\.+/, '');
  let name = safe || 'image.img';
  // موتور v86 فقط raw/img/iso را می‌شناسد؛ پسوند ناشناس را به img تبدیل کن
  if (!/\.(iso|img|raw)$/i.test(name)) {
    name = name.replace(/\.[a-z0-9]+$/i, '') + '.img';
  }
  return new Promise((resolve, reject) => {
    const panel = showUploadPanel(name);
    const xhr = new XMLHttpRequest();
    xhr.open('POST', '/api/upload-image?name=' + encodeURIComponent(name), true);
    xhr.setRequestHeader('Content-Type', 'application/octet-stream');
    xhr.upload.onprogress = (event) => {
      if (event.lengthComputable) panel.set(event.loaded / event.total);
    };
    xhr.onload = () => {
      panel.done();
      let json = {};
      try { json = JSON.parse(xhr.responseText); } catch { /* بدنه نامعتبر */ }
      if (xhr.status === 200 && json.ok) {
        resolve({ name: json.name || name, size: json.size || 0, path: json.path || '' });
      } else {
        reject(new Error(json.error || 'آپلود ناموفق بود (' + xhr.status + ').'));
      }
    };
    xhr.onerror = () => { panel.done(); reject(new Error('ارتباط هنگام آپلود قطع شد.')); };
    xhr.send(file);
  });
}

// فایل را از حافظهٔ گوشی می‌گیرد، به کتابخانه آپلود می‌کند و وضعیت را تازه می‌کند
async function importImageFromDevice(accept) {
  const file = await pickLocalFile(accept || '.iso,.img,.raw,application/octet-stream');
  if (!file) return null;
  const result = await uploadImageXHR(file);
  toast(`فایل «${result.name}» (${fmtBytes(result.size)}) به کتابخانه اضافه شد.`, 'success');
  S = await api('app_state');
  return result;
}

// جایگزین یکدست «انتخاب مسیر»:
//   دسکتاپ → دیالوگ بومی (rfd)  |  اندروید → انتخابگر گوشی + آپلود به کتابخانه
async function pickImagePath(accept) {
  if (!isAndroid()) {
    const result = await api('pick_path', { kind: 'file' });
    return result.path || '';
  }
  const imported = await importImageFromDevice(accept);
  if (!imported) return '';
  const disk = (S.disks || []).find((d) => d.name === imported.name);
  return imported.path || (disk ? disk.path : '');
}

/* ─────────────────────────── توست و مودال ─────────────────────────── */

function toast(message, type = 'info') {
  const root = $('#toasts');
  const el = document.createElement('div');
  el.className = 'toast ' + type;
  el.textContent = message;
  root.appendChild(el);
  setTimeout(() => {
    el.style.opacity = '0';
    el.style.transition = 'opacity 0.3s';
    setTimeout(() => el.remove(), 320);
  }, 4200);
}

function openModal(html, opts = {}) {
  const overlay = document.createElement('div');
  overlay.className = 'modal-overlay';
  const size = opts.lg ? ' modal-lg' : opts.sm ? ' modal-sm' : '';
  overlay.innerHTML = `<div class="modal${size}">${html}</div>`;
  $('#modal-root').appendChild(overlay);
  const close = () => overlay.remove();
  overlay.addEventListener('mousedown', (e) => {
    if (e.target === overlay) close();
  });
  hydrateIcons(overlay);
  return { overlay, close };
}

function confirmDialog({ title, message, okLabel = 'حذف', danger = true, onOk }) {
  return new Promise((resolve) => {
    const { close } = openModal(
      `
    <div class="modal-head"><h3>${escapeHtml(title)}</h3></div>
    <div class="modal-body"><p style="margin:0">${message}</p></div>
    <div class="modal-foot">
      <button class="btn btn-ghost" data-close>انصراف</button>
      <button class="btn ${danger ? 'btn-danger' : 'btn-primary'}" data-ok>${escapeHtml(okLabel)}</button>
    </div>`,
      { sm: true }
    );
    const modal = $('#modal-root').lastElementChild;
    $('.modal [data-close]', modal).addEventListener('click', () => {
      close();
      resolve(false);
    });
    $('.modal [data-ok]', modal).addEventListener('click', async () => {
      try {
        if (onOk) await onOk();
        close();
        resolve(true);
      } catch (error) {
        toast(String(error.message || error), 'error');
      }
    });
  });
}

/* ─────────────────────────── وضعیت برنامه ─────────────────────────── */

let S = null; // آخرین وضعیت کامل دریافتی از بک‌اند
let currentView = 'dashboard';
let pollTimer = null;
let pollBusy = false;
let lastRenderKey = '';

// موتور v86 (اندروید): پیش‌بارگذاری اجرا با یک ماشین مشخص از لیست ماشین‌ها
let v86Launch = null; // { machine } یا null
let v86Handle = null; // هندل فعال PV86
let v86LastConfig = null; // آخرین پیکربندی اجرا برای بازگردانی وضعیت

const V86_RAM_OPTIONS = [32, 64, 96, 128, 192, 256, 384, 512, 768, 1024];
const V86_DISK_MB_OPTIONS = [64, 128, 256, 512, 1024, 2048, 4096, 8192];

function isAndroid() {
  return !!(S && S.os === 'android');
}

function gotoView(view) {
  currentView = view;
  $$('#nav .nav-btn').forEach((b) => b.classList.toggle('active', b.dataset.view === view));
  renderView(view);
}

function runningInfo(id) {
  return (S && S.running && S.running[String(id)]) || null;
}

function osTypeLabel(value) {
  const map = { Windows: 'ویندوز', Linux: 'لینوکس', FreeBSD: 'FreeBSD', 'Android-x86': 'اندروید x86', DOS: 'DOS' };
  return map[value] || value || 'سایر';
}

function accelLabel(value) {
  const map = { auto: 'خودکار', kvm: 'KVM', whpx: 'WHPX', hvf: 'HVF', tcg: 'TCG (نرم‌افزاری)' };
  return map[value] || value;
}

function applyTheme(theme) {
  const t = theme === 'dark' ? 'dark' : 'light';
  document.body.dataset.theme = t;
  const btn = $('#theme-btn');
  if (btn) {
    btn.innerHTML = `<span data-icon="${t === 'dark' ? 'sun' : 'moon'}"></span>`;
    btn.title = t === 'dark' ? 'رفتن به تم روشن' : 'رفتن به تم تیره';
    hydrateIcons(btn.parentElement);
  }
}

async function setTheme(theme) {
  applyTheme(theme);
  try {
    const settings = { ...(S?.settings || {}), theme };
    await api('save_settings', { settings });
    if (S) S.settings.theme = theme;
    toast(theme === 'dark' ? 'تم تیره فعال شد.' : 'تم روشن فعال شد.', 'success');
  } catch (error) {
    toast(String(error.message || error), 'error');
  }
}

/* ─────────────────────────── گیت ورود ─────────────────────────── */

const DISTRO_COMMANDS = {
  debian: 'sudo apt update\nsudo apt install qemu-system-x86 qemu-utils',
  fedora: 'sudo dnf install qemu-kvm qemu-img',
  arch: 'sudo pacman -S qemu-full',
  opensuse: 'sudo zypper install qemu-x86 qemu-tools',
};

function showGate() {
  $('#shell').classList.add('hidden');
  $('#gate').classList.remove('hidden');
  if (!S) return;
  $('#gate-version').textContent = 'v' + S.version;
  const isWindows = S.os === 'windows';
  $('#gate-linux').classList.toggle('hidden', isWindows);
  $('#gate-windows').classList.toggle('hidden', !isWindows);
  if (S.os === 'android') {
    // روی اندروید نصب QEMU ممکن نیست؛ فقط راهنمای اندروید نشان داده می‌شود
    const installBlock = $('#gate-linux .gate-install');
    if (installBlock) installBlock.classList.add('hidden');
    const alertText = $('#gate-linux .gate-alert p');
    if (alertText) {
      alertText.textContent =
        'این نسخهٔ اندروید PersianVM است و رابط کاربری کامل برنامه را اجرا می‌کند؛ ' +
        'اما موتور QEMU برای اندروید در دسترس نیست و اجرای ماشین‌های مجازی فقط در نسخهٔ ویندوز و لینوکس ممکن است.';
    }
  }
  updateGateStatus();
}

function updateGateStatus() {
  if (!S) return;
  const isWindows = S.os === 'windows';
  if (isWindows) {
    const messageEl = $('#gate-win-message');
    const progressWrap = $('#gate-progress-wrap');
    const fill = $('#gate-progress');
    const label = $('#gate-progress-label');
    const dl = S.download || { state: 'idle', message: '' };
    messageEl.textContent = dl.message || 'در حال آماده‌سازی…';
    if (dl.state === 'downloading') {
      progressWrap.classList.remove('hidden');
      const total = dl.total || 0;
      const pct = total > 0 ? Math.min(100, Math.round((dl.received / total) * 100)) : 0;
      fill.style.width = pct + '%';
      label.textContent = `${(dl.received / 1048576).toFixed(1)} / ${(total / 1048576).toFixed(1)} MB (${pct}%)`;
    } else if (dl.state === 'installing') {
      progressWrap.classList.add('hidden');
    } else {
      progressWrap.classList.add('hidden');
    }
  }
}

function bindGate() {
  $$('#gate-distro-tabs .gate-tab').forEach((tab) => {
    tab.addEventListener('click', () => {
      $$('#gate-distro-tabs .gate-tab').forEach((t) => t.classList.remove('active'));
      tab.classList.add('active');
      $('#gate-install-cmd').textContent = DISTRO_COMMANDS[tab.dataset.distro] || '';
    });
  });

  const verify = async (inputId, errorId) => {
    const path = $(inputId).value.trim();
    const errorEl = $(errorId);
    errorEl.classList.add('hidden');
    if (!path) {
      errorEl.textContent = 'مسیر را وارد کن یا با دکمهٔ «انتخاب» پیدا کن.';
      errorEl.classList.remove('hidden');
      return;
    }
    try {
      const result = await api('set_qemu_path', { path });
      if (!result.locked) {
        S = await api('app_state');
        enterApp();
        toast('QEMU شناسایی شد؛ خوش آمدی!', 'success');
      }
    } catch (error) {
      errorEl.textContent = String(error.message || error);
      errorEl.classList.remove('hidden');
    }
  };

  $('#gate-verify-btn').addEventListener('click', () => verify('#gate-path', '#gate-error'));
  $('#gate-verify-btn-win').addEventListener('click', () => verify('#gate-path-win', '#gate-error-win'));

  $('#gate-browse').addEventListener('click', async () => {
    try {
      const result = await api('pick_path', { kind: 'folder' });
      if (result.path) $('#gate-path').value = result.path;
    } catch (error) {
      toast(String(error.message || error), 'error');
    }
  });

  $('#gate-browse-win').addEventListener('click', async () => {
    try {
      const result = await api('pick_path', { kind: 'folder' });
      if (result.path) $('#gate-path-win').value = result.path;
    } catch (error) {
      toast(String(error.message || error), 'error');
    }
  });

  $('#gate-rescan-btn').addEventListener('click', async () => {
    try {
      const result = await apiRaw('unlock_check');
      if (result.data && !result.data.locked) {
        S = await api('app_state');
        enterApp();
        toast('QEMU به‌صورت خودکار پیدا شد!', 'success');
      } else {
        toast('هنوز QEMU پیدا نشد؛ اول نصبش کن و مسیرش را وارد کن.', 'error');
      }
    } catch (error) {
      toast(String(error.message || error), 'error');
    }
  });

  $('#gate-run-installer').addEventListener('click', async () => {
    try {
      await api('launch_installer');
      toast('نصاب اجرا شد؛ مراحل نصب را کامل کن.', 'success');
    } catch (error) {
      toast(String(error.message || error), 'error');
    }
  });

  const openPage = async () => {
    try {
      await api('open_installer_page');
    } catch (error) {
      toast(String(error.message || error), 'error');
    }
  };
  $('#gate-open-qemu-page').addEventListener('click', openPage);
  $('#gate-open-qemu-page-win').addEventListener('click', openPage);
}

/* ─────────────────────────── ورود به برنامه ─────────────────────────── */

function enterApp() {
  $('#gate').classList.add('hidden');
  $('#shell').classList.remove('hidden');
  $('#ver-badge').textContent = 'v' + S.version;
  const navVmrun = $('#nav-vmrun');
  if (navVmrun) navVmrun.classList.toggle('hidden', !isAndroid());
  bindMobileNav();
  $('#rubika-link').addEventListener('click', (e) => {
    e.preventDefault();
    api('open_url', { url: S.rubika_url }).catch(() => {});
  });
  const dataBtn = $('#data-dir-btn');
  dataBtn.innerHTML = `<span data-icon="folder"></span>`;
  if (isAndroid()) {
    dataBtn.classList.add('hidden');
  } else {
    dataBtn.classList.remove('hidden');
    dataBtn.addEventListener('click', () => api('open_data_dir').catch(() => {}));
  }
  $('#theme-btn').addEventListener('click', () => {
    setTheme(document.body.dataset.theme === 'dark' ? 'light' : 'dark');
  });
  applyTheme(S.settings.theme);
  hydrateIcons($('.sidebar'));
  bindNav();
  renderView(currentView);
  startPolling();
  renderUpdateBanner();
}

function bindNav() {
  $$('#nav .nav-btn').forEach((btn) => {
    btn.addEventListener('click', async () => {
      const target = btn.dataset.view;
      if (target === currentView) return;
      if (currentView === 'vmrun' && v86Handle && target !== 'vmrun') {
        const ok = await confirmDialog({
          title: 'ماشین در حال اجراست',
          message: 'با رفتن به صفحهٔ دیگر اجرای ماشین متوقف می‌شود (وضعیت ذخیره‌شده از بین نمی‌رود اگر قبلاً ذخیره‌اش کرده باشی). ادامه بدهم؟',
          okLabel: 'متوقف کن و برو',
          onOk: async () => {
            if (v86Handle) await v86Handle.stop();
          },
        });
        if (!ok) return;
      }
      currentView = target;
      $$('#nav .nav-btn').forEach((b) => b.classList.toggle('active', b === btn));
      renderView(currentView);
      // در موبایل بعد از انتخاب صفحه، کشوی منو بسته می‌شود
      document.body.classList.remove('nav-open');
    });
  });
}

/* ─── منوی کناری در موبایل (کشو) ─── */

function bindMobileNav() {
  if (bindMobileNav.done) return;
  bindMobileNav.done = true;
  const toggle = $('#nav-toggle');
  const backdrop = $('#nav-backdrop');
  if (toggle) toggle.addEventListener('click', () => document.body.classList.toggle('nav-open'));
  if (backdrop) backdrop.addEventListener('click', () => document.body.classList.remove('nav-open'));
}

const VIEW_TITLES = {
  dashboard: 'داشبورد',
  vms: 'ماشین‌های مجازی',
  vmrun: 'اجرای ماشین (v86)',
  disks: 'درایوهای دیسک',
  settings: 'تنظیمات',
  about: 'درباره و آپدیت',
};

function renderView(view) {
  currentView = view;
  $('#view-title').textContent = VIEW_TITLES[view] || view;
  const root = $('#view');
  root.scrollTop = 0;
  lastRenderKey = stateKey();
  if (view === 'dashboard') renderDashboard(root);
  else if (view === 'vms') renderVms(root);
  else if (view === 'vmrun') renderVmRun(root);
  else if (view === 'disks') renderDisks(root);
  else if (view === 'settings') renderSettings(root);
  else if (view === 'about') renderAbout(root);
  hydrateIcons(root);
}

/* ─────────────────────────── استخراج خودکار ─────────────────────────── */

function stateKey() {
  if (!S) return '';
  const running = Object.keys(S.running || {}).sort().join(',');
  const paused = Object.entries(S.running || {})
    .map(([id, info]) => id + (info.paused ? 'p' : 'r'))
    .sort()
    .join(',');
  const disks = (S.disks || []).length;
  const update = S.update && S.update.has_update ? S.update.latest_version : '';
  return `${running}|${paused}|${disks}|${update}|${S.machines.length}`;
}

function startPolling() {
  if (pollTimer) clearInterval(pollTimer);
  pollTimer = setInterval(async () => {
    if (pollBusy || document.hidden || !S) return;
    pollBusy = true;
    try {
      const next = await api('app_state');
      if (next.locked) {
        S = next;
        showGate();
        return;
      }
      S = next;
      updateGateStatus();
      renderUpdateBanner();
      const key = stateKey();
      if (key !== lastRenderKey && !$('#modal-root').children.length) {
        if (['dashboard', 'vms', 'disks'].includes(currentView)) {
          renderView(currentView);
        }
      }
    } catch {
      /* قطع موقت ارتباط مهم نیست؛ دور بعد تلاش می‌شود */
    } finally {
      pollBusy = false;
    }
  }, 2500);
}

function renderUpdateBanner() {
  const banner = $('#update-banner');
  if (!banner) return;
  const update = S && S.update;
  if (update && update.has_update) {
    banner.classList.remove('hidden');
    banner.innerHTML = `
      <span data-icon="download"></span>
      <span>نسخهٔ جدید <strong>${escapeHtml(update.latest_version)}</strong> از PersianVM منتشر شده است
      (نسخهٔ فعلی: ${escapeHtml(update.current_version)}).</span>
      <span class="spacer"></span>
      <button class="btn btn-primary btn-sm" data-act="open">مشاهده و دانلود</button>
      <button class="icon-btn" data-act="close" title="بستن"><span data-icon="x"></span></button>`;
    hydrateIcons(banner);
    $('[data-act="open"]', banner).addEventListener('click', () => {
      api('open_url', { url: update.url }).catch(() => {});
    });
    $('[data-act="close"]', banner).addEventListener('click', () => {
      banner.classList.add('hidden');
    });
  } else {
    banner.classList.add('hidden');
    banner.innerHTML = '';
  }
}

/* ─────────────────────────── نمای داشبورد ─────────────────────────── */

function vmStatusChip(vm) {
  const run = runningInfo(vm.id);
  if (!run) return `<span class="chip"><span class="dot"></span> خاموش</span>`;
  if (run.paused) return `<span class="chip paused"><span class="dot"></span> متوقف موقت</span>`;
  return `<span class="chip running"><span class="dot"></span> در حال اجرا</span>`;
}

function vmActionButtons(vm, compact = false) {
  const run = runningInfo(vm.id);
  const size = compact ? 'btn-sm' : 'btn-sm';
  const buttons = [];
  if (isAndroid()) {
    // روی اندروید اجرا با موتور v86 داخل خود برنامه انجام می‌شود
    buttons.push(`<button class="btn btn-success ${size}" data-vm-act="v86start" data-id="${vm.id}" title="اجرا با v86"><span data-icon="play"></span> اجرا با v86</button>`);
    if (!compact) {
      buttons.push(`<button class="btn btn-ghost ${size}" data-vm-act="edit" data-id="${vm.id}" title="ویرایش"><span data-icon="edit"></span></button>`);
      buttons.push(`<button class="btn btn-danger-ghost ${size}" data-vm-act="delete" data-id="${vm.id}" title="حذف"><span data-icon="trash"></span></button>`);
    }
    return buttons.join('');
  }
  if (!run) {
    buttons.push(`<button class="btn btn-success ${size}" data-vm-act="start" data-id="${vm.id}" title="اجرا"><span data-icon="play"></span> اجرا</button>`);
  } else {
    if (!run.paused) {
      buttons.push(`<button class="btn btn-ghost ${size}" data-vm-act="pause" data-id="${vm.id}" title="توقف موقت"><span data-icon="pause"></span></button>`);
    } else {
      buttons.push(`<button class="btn btn-ghost ${size}" data-vm-act="resume" data-id="${vm.id}" title="ادامه"><span data-icon="play"></span></button>`);
    }
    buttons.push(`<button class="btn btn-ghost ${size}" data-vm-act="reset" data-id="${vm.id}" title="ری‌استارت"><span data-icon="reset"></span></button>`);
    buttons.push(`<button class="btn btn-danger-ghost ${size}" data-vm-act="stop" data-id="${vm.id}" title="خاموش کردن"><span data-icon="stop"></span></button>`);
  }
  buttons.push(`<button class="btn btn-ghost ${size}" data-vm-act="snapshots" data-id="${vm.id}" title="اسنپ‌شات‌ها"><span data-icon="camera"></span></button>`);
  if (!compact) {
    buttons.push(`<button class="btn btn-ghost ${size}" data-vm-act="log" data-id="${vm.id}" title="گزارش اجرا"><span data-icon="list"></span></button>`);
    buttons.push(`<button class="btn btn-ghost ${size}" data-vm-act="edit" data-id="${vm.id}" title="ویرایش"><span data-icon="edit"></span></button>`);
    buttons.push(`<button class="btn btn-danger-ghost ${size}" data-vm-act="delete" data-id="${vm.id}" title="حذف"><span data-icon="trash"></span></button>`);
  }
  return buttons.join('');
}

function bindVmActionButtons(root) {
  $$('[data-vm-act]', root).forEach((btn) => {
    btn.addEventListener('click', async () => {
      const id = Number(btn.dataset.id);
      const action = btn.dataset.vmAct;
      const vm = (S.machines || []).find((m) => m.id === id);
      try {
        if (action === 'v86start') {
          v86Launch = { machine: vm || null };
          gotoView('vmrun');
          return;
        } else if (action === 'start') {
          const result = await api('start_vm', { id });
          toast(`ماشین «${vm ? vm.name : ''}» اجرا شد؛ پنجرهٔ QEMU را ببین.`, 'success');
          (result.warnings || []).forEach((w) => toast(w, 'warning'));
        } else if (action === 'edit') {
          openVmWizard(vm);
          return;
        } else if (action === 'snapshots') {
          openSnapshotsModal(vm);
          return;
        } else if (action === 'log') {
          openLogModal(vm);
          return;
        } else if (action === 'delete') {
          confirmDialog({
            title: 'حذف ماشین مجازی',
            message: `ماشین «<b>${escapeHtml(vm ? vm.name : '')}</b>» از لیست حذف می‌شود.<br>فایل دیسک حذف نمی‌شود و از دست نمی‌رود.`,
            okLabel: 'حذف کن',
            onOk: async () => {
              await api('delete_vm', { id });
              S = await api('app_state');
              renderView(currentView);
              toast('ماشین حذف شد.', 'success');
            },
          });
          return;
        } else if (action === 'log') {
          await api('open_log', { id });
          return;
        } else {
          const message = await api('vm_action', { id, action });
          toast(message.message || 'انجام شد.', 'success');
        }
        S = await api('app_state');
        renderView(currentView);
      } catch (error) {
        toast(String(error.message || error), 'error');
      }
    });
  });
}

function renderDashboard(root) {
  const machines = S.machines || [];
  const runningCount = Object.keys(S.running || {}).length;
  const diskCount = (S.disks || []).length;
  const qemu = S.qemu || {};

  const engineLabel = isAndroid()
    ? 'v86 (موتور داخلی)'
    : (qemu.found ? escapeHtml((qemu.version || '').slice(0, 60)) : 'QEMU نیست');
  const engineTitle = isAndroid() ? 'موتور مجازی‌سازی v86' : 'موتور مجازی‌سازی QEMU';

  root.innerHTML = `
    <div class="grid grid-cols-4">
      <div class="card stat-card"><div class="stat-value">${machines.length}</div><div class="stat-title">ماشین مجازی ذخیره‌شده</div></div>
      <div class="card stat-card"><div class="stat-value">${runningCount}</div><div class="stat-title">در حال اجرا</div></div>
      <div class="card stat-card"><div class="stat-value">${diskCount}</div><div class="stat-title">درایو دیسک مدیریت‌شده</div></div>
      <div class="card stat-card"><div class="stat-value" style="font-size:15px;line-height:2.4">${engineLabel}</div><div class="stat-title">${engineTitle}</div></div>
    </div>

    <div class="section-title">
      کتابخانهٔ ماشین‌ها <span class="line"></span>
      <button class="btn btn-primary btn-sm" data-act="new-vm"><span data-icon="plus"></span> ساخت ماشین مجازی</button>
    </div>
    <div id="vm-list">${machines.length ? machines.map(vmRowHtml).join('') : `
      <div class="empty">
        <span data-icon="monitor"></span>
        <div>هنوز هیچ ماشین مجازی نساخته‌ای.</div>
        <button class="btn btn-primary" data-act="new-vm-empty"><span data-icon="plus"></span> اولین ماشین را بساز</button>
      </div>`}
    </div>`;

  bindVmActionButtons(root);
  $$('[data-act="new-vm"], [data-act="new-vm-empty"]', root).forEach((btn) => {
    btn.addEventListener('click', () => openVmWizard(null));
  });
  $$('.vm-name', root).forEach((el) => {
    el.addEventListener('click', () => {
      const vm = (S.machines || []).find((m) => m.id === Number(el.dataset.id));
      if (vm) openVmWizard(vm);
    });
  });
}

function vmRowHtml(vm) {
  const disks = vm.disks || [];
  const spec = [
    osTypeLabel(vm.os_type),
    `${vm.cpu_cores} هستهٔ CPU`,
    fmtRam(vm.memory_mb),
    disks.length ? `${disks.length} دیسک` : 'بدون دیسک',
    vm.iso_path ? 'ISO متصل' : null,
    `شتاب‌دهی: ${accelLabel(vm.acceleration)}`,
  ].filter(Boolean).join('<span class="sep">•</span>');
  return `
    <div class="vm-row">
      <div class="vm-icon"><span data-icon="monitor"></span></div>
      <div class="vm-info">
        <div class="vm-name" data-id="${vm.id}">${escapeHtml(vm.name)}</div>
        <div class="vm-specs">${spec}</div>
      </div>
      ${vmStatusChip(vm)}
      <div class="vm-actions">${vmActionButtons(vm)}</div>
    </div>`;
}

/* ─────────────────────────── نمای ماشین‌ها ─────────────────────────── */

function renderVms(root) {
  const machines = S.machines || [];
  root.innerHTML = `
    <div class="card">
      <div class="card-head">
        <h3><span data-icon="monitor"></span> لیست ماشین‌های مجازی</h3>
        <button class="btn btn-primary" data-act="new-vm"><span data-icon="plus"></span> ساخت ماشین مجازی</button>
      </div>
      ${machines.length ? machines.map(vmRowHtml).join('') : `
        <div class="empty">
          <span data-icon="monitor"></span>
          <div>هنوز هیچ ماشین مجازی نساخته‌ای.</div>
          <button class="btn btn-primary" data-act="new-vm"><span data-icon="plus"></span> اولین ماشین را بساز</button>
        </div>`}
    </div>`;
  bindVmActionButtons(root);
  $$('[data-act="new-vm"]', root).forEach((btn) => btn.addEventListener('click', () => openVmWizard(null)));
  $$('.vm-name', root).forEach((el) => {
    el.addEventListener('click', () => {
      const vm = (S.machines || []).find((m) => m.id === Number(el.dataset.id));
      if (vm) openVmWizard(vm);
    });
  });
}

/* ─── ویزارد ساخت / ویرایش ماشین ─── */

const RAM_OPTIONS = [512, 1024, 2048, 3072, 4096, 6144, 8192, 12288, 16384, 24576, 32768, 65536];

/* ─── ویزارد اندرویدی ماشین (موتور v86) ─── */

function openVmWizardAndroid(vm) {
  const editing = !!vm;
  const v = vm || {
    name: 'ماشین مجازی جدید',
    os_type: 'Linux',
    memory_mb: 128,
    cpu_cores: 1,
    boot_order: 'auto',
    iso_path: '',
    disks: [],
    disk_size_gb: 1,
    id: 0,
  };
  v.iso_path = v.iso_path || '';
  const disks = (v.disks || []).map((d) => ({ ...d }));

  const { close, overlay } = openModal(
    `
    <div class="modal-head">
      <h3>${editing ? 'ویرایش ماشین مجازی (v86)' : 'ساخت ماشین مجازی جدید (v86)'}</h3>
      <button class="icon-btn" data-close title="بستن"><span data-icon="x"></span></button>
    </div>
    <div class="modal-body">
      <p class="modal-note">ماشین‌های اندرویدی با موتور داخلی v86 اجرا می‌شوند؛ دیسک‌ها باید قالب raw داشته باشند و رم مناسب این موتور بین ۳۲ تا ۱۰۲۴ مگابایت است.</p>
      <div class="form-grid">
        <div class="field full"><label>نام ماشین</label><input class="input" id="w86-name" value="${escapeHtml(v.name)}" /></div>
        <div class="field"><label>سیستم‌عامل</label>
          <select class="select" id="w86-os">
            ${['Linux', 'Windows', 'FreeBSD', 'Android-x86', 'DOS', 'سایر'].map((o) => `<option value="${o}" ${v.os_type === o ? 'selected' : ''}>${osTypeLabel(o)}</option>`).join('')}
          </select>
        </div>
        <div class="field"><label>حافظهٔ رم</label>
          <select class="select" id="w86-ram">
            ${V86_RAM_OPTIONS.map((o) => `<option value="${o}" ${Number(v.memory_mb) === o ? 'selected' : ''}>${o} مگابایت</option>`).join('')}
          </select>
        </div>
        <div class="field"><label>ترتیب بوت</label>
          <select class="select" id="w86-boot">
            <option value="auto" ${v.boot_order === 'auto' ? 'selected' : ''}>خودکار (ISO اول، بعد دیسک)</option>
            <option value="d" ${v.boot_order === 'd' ? 'selected' : ''}>اول CD-ROM</option>
            <option value="c" ${v.boot_order === 'c' ? 'selected' : ''}>اول دیسک سخت</option>
          </select>
        </div>
        <div class="field full"><label>فایل ISO (CD-ROM) — اختیاری</label>
          <select class="select" id="w86-iso">
            <option value="">— بدون ISO —</option>
            ${(S.disks || []).filter((d) => (d.name || '').toLowerCase().endsWith('.iso')).map((d) => `<option value="${escapeHtml(d.path)}" ${v.iso_path === d.path ? 'selected' : ''}>${escapeHtml(d.name)} (${d.info ? fmtBytes(d.info['virtual-size']) : '?'})</option>`).join('')}
          </select>
          <button class="btn btn-ghost btn-sm" id="w86-import-iso" type="button" style="margin-top:8px"><span data-icon="disc"></span> انتخاب فایل ISO از حافظهٔ گوشی</button>
        </div>
      </div>

      <div class="field full">
        <label>دیسک سخت (raw)</label>
        <div id="w86-disk-list" style="display:flex;flex-direction:column;gap:8px"></div>
        <div class="input-row" style="margin-top:8px">
          <select class="select" id="w86-existing-disk">
            <option value="">— افزودن دیسک موجود از کتابخانه —</option>
            ${(S.disks || []).filter((d) => !(d.name || '').toLowerCase().endsWith('.iso')).map((d) => `<option value="${escapeHtml(d.path)}">${escapeHtml(d.name)} (${d.info ? fmtBytes(d.info['virtual-size']) : '?'})</option>`).join('')}
          </select>
          <button class="btn btn-ghost" id="w86-add-disk">افزودن</button>
          <button class="btn btn-ghost" id="w86-toggle-new-disk"><span data-icon="plus"></span> ساخت دیسک جدید</button>
          <button class="btn btn-ghost" id="w86-import-disk"><span data-icon="download"></span> از گوشی</button>
        </div>
        <div id="w86-new-disk-form" class="hidden" style="margin-top:10px;border:1px dashed var(--border-strong);border-radius:10px;padding:12px">
          <div class="form-grid">
            <div class="field"><label>نام فایل دیسک</label><input class="input ltr" id="w86-new-disk-name" value="${escapeHtml(v.name || 'disk')}" /></div>
            <div class="field"><label>حجم</label>
              <select class="select" id="w86-new-disk-size">
                ${V86_DISK_MB_OPTIONS.map((o) => `<option value="${o}" ${o === 256 ? 'selected' : ''}>${o >= 1024 ? (o / 1024) + ' گیگابایت' : o + ' مگابایت'}</option>`).join('')}
              </select>
            </div>
          </div>
          <p class="modal-note" style="margin-top:8px">دیسک raw در پوشهٔ داده‌های برنامه ساخته می‌شود (فایل کم‌حجم که با نوشتن داده بزرگ می‌شود).</p>
        </div>
      </div>
    </div>
    <div class="modal-foot">
      <button class="btn btn-ghost" data-close>انصراف</button>
      <button class="btn btn-primary" id="w86-save"><span data-icon="check"></span> ${editing ? 'ذخیرهٔ تغییرات' : 'ساخت ماشین'}</button>
    </div>`,
    { lg: true }
  );

  const modal = overlay.querySelector('.modal');
  $$('[data-close]', modal).forEach((b) => b.addEventListener('click', close));

  function renderDiskList() {
    const list = $('#w86-disk-list', modal);
    if (!disks.length) {
      list.innerHTML = `<p class="modal-note" style="margin:0">هیچ دیسکی متصل نیست؛ یک دیسک موجود اضافه کن یا دیسک جدید بساز.</p>`;
      return;
    }
    list.innerHTML = disks
      .map(
        (d, index) => `
      <div class="disk-chip">
        <span data-icon="disk"></span>
        <span class="path" title="${escapeHtml(d.path)}">${escapeHtml(d.path)}</span>
        <button class="icon-btn" data-remove="${index}" title="جدا کردن"><span data-icon="x"></span></button>
      </div>`
      )
      .join('');
    hydrateIcons(list);
    $$('[data-remove]', list).forEach((btn) => {
      btn.addEventListener('click', () => {
        disks.splice(Number(btn.dataset.remove), 1);
        renderDiskList();
      });
    });
  }
  renderDiskList();

  $('#w86-toggle-new-disk', modal).addEventListener('click', () => {
    $('#w86-new-disk-form', modal).classList.toggle('hidden');
  });

  $('#w86-add-disk', modal).addEventListener('click', () => {
    const path = $('#w86-existing-disk', modal).value;
    if (!path) {
      toast('اول یک دیسک از لیست انتخاب کن یا دیسک جدید بساز.', 'error');
      return;
    }
    if (disks.some((d) => d.path === path)) return;
    disks.push({ path, format: 'raw', interface: 'ide' });
    renderDiskList();
  });

  // ── انتخاب فایل ISO از حافظهٔ گوشی (انتخابگر بومی + آپلود) ──
  $('#w86-import-iso', modal).addEventListener('click', async () => {
    try {
      const imported = await importImageFromDevice('.iso,application/octet-stream');
      if (!imported) return;
      const select = $('#w86-iso', modal);
      if (![...select.options].some((o) => o.value === imported.path)) {
        const opt = document.createElement('option');
        opt.value = imported.path;
        opt.textContent = `${imported.name} (${fmtBytes(imported.size)})`;
        select.appendChild(opt);
      }
      select.value = imported.path;
    } catch (error) {
      toast(String(error.message || error), 'error');
    }
  });

  // ── گرفتن دیسک raw از حافظهٔ گوشی و اتصال مستقیم به ماشین ──
  $('#w86-import-disk', modal).addEventListener('click', async () => {
    try {
      const imported = await importImageFromDevice('.img,.raw,application/octet-stream');
      if (!imported) return;
      const select = $('#w86-existing-disk', modal);
      if (![...select.options].some((o) => o.value === imported.path)) {
        const opt = document.createElement('option');
        opt.value = imported.path;
        opt.textContent = `${imported.name} (${fmtBytes(imported.size)})`;
        select.appendChild(opt);
      }
      if (!disks.some((d) => d.path === imported.path)) {
        disks.push({ path: imported.path, format: 'raw', interface: 'ide' });
        renderDiskList();
        toast('دیسک گرفته‌شده از گوشی به ماشین متصل شد.', 'success');
      }
    } catch (error) {
      toast(String(error.message || error), 'error');
    }
  });

  $('#w86-save', modal).addEventListener('click', async () => {
    const name = $('#w86-name', modal).value.trim();
    const os = $('#w86-os', modal).value;
    const ram = Number($('#w86-ram', modal).value) || 128;
    const boot = $('#w86-boot', modal).value;
    const iso = $('#w86-iso', modal).value;
    const createForm = $('#w86-new-disk-form', modal);
    try {
      let createDiskPayload = null;
      if (!createForm.classList.contains('hidden')) {
        const diskName = $('#w86-new-disk-name', modal).value.trim() || name;
        const sizeMb = Number($('#w86-new-disk-size', modal).value) || 256;
        createDiskPayload = { name: diskName, size_mb: sizeMb, format: 'raw', preallocation: 'off' };
      }
      let createdPath = null;
      if (createDiskPayload) {
        const result = await api('create_disk', createDiskPayload);
        createdPath = result.created;
        if (!disks.some((d) => d.path === createdPath)) {
          disks.push({ path: createdPath, format: 'raw', interface: 'ide' });
        }
      }
      if (!disks.length) {
        toast('یک دیسک به ماشین متصل کن (یا دیسک جدید بساز).', 'error');
        return;
      }
      const vmPayload = {
        id: v.id || 0,
        name,
        os_type: os,
        machine: 'pc',
        cpu_cores: 1,
        memory_mb: ram,
        acceleration: 'tcg',
        boot_order: boot,
        vga: 'std',
        display: 'default',
        vnc: false,
        vnc_port: 5900,
        network: false,
        audio: false,
        usb_tablet: true,
        iso_path: iso || null,
        extra_args: '',
        disks: disks.map((d) => ({ path: d.path, format: 'raw', interface: 'ide' })),
        disk_size_gb: 1,
      };
      await api('save_vm', { vm: vmPayload });
      close();
      S = await api('app_state');
      renderView(currentView);
      toast(editing ? 'تغییرات ماشین ذخیره شد.' : 'ماشین ساخته شد؛ با دکمهٔ «اجرا با v86» روشنش کن.', 'success');
    } catch (error) {
      toast(String(error.message || error), 'error');
    }
  });
}

function openVmWizard(vm) {
  if (isAndroid()) {
    openVmWizardAndroid(vm);
    return;
  }
  const editing = !!vm;
  const v = vm || {
    name: 'ماشین مجازی جدید',
    os_type: 'Windows',
    machine: 'q35',
    cpu_cores: (S.settings && S.settings.default_cpu) || 2,
    memory_mb: (S.settings && S.settings.default_ram_mb) || 4096,
    acceleration: 'auto',
    boot_order: 'auto',
    vga: 'std',
    display: 'default',
    vnc: false,
    vnc_port: 5900,
    network: true,
    audio: true,
    usb_tablet: true,
    iso_path: '',
    extra_args: '',
    disks: [],
    disk_size_gb: (S.settings && S.settings.default_disk_gb) || 40,
    id: 0,
  };
  v.iso_path = v.iso_path || '';

  const { close, overlay } = openModal(
    `
    <div class="modal-head">
      <h3>${editing ? 'ویرایش ماشین مجازی' : 'ساخت ماشین مجازی جدید'}</h3>
      <button class="icon-btn" data-close title="بستن"><span data-icon="x"></span></button>
    </div>
    <div class="modal-body">
      <div class="form-grid">
        <div class="field full"><label>نام ماشین</label><input class="input" id="w-name" value="${escapeHtml(v.name)}" /></div>
        <div class="field"><label>سیستم‌عامل</label>
          <select class="select" id="w-os">
            ${['Windows', 'Linux', 'FreeBSD', 'Android-x86', 'DOS', 'سایر'].map((o) => `<option value="${o}" ${v.os_type === o ? 'selected' : ''}>${osTypeLabel(o)}</option>`).join('')}
          </select>
        </div>
        <div class="field"><label>پلتفرم (چیپ‌ست)</label>
          <select class="select" id="w-machine">
            <option value="q35" ${v.machine === 'q35' ? 'selected' : ''}>Q35 (مدرن)</option>
            <option value="pc" ${v.machine === 'pc' ? 'selected' : ''}>PC (کلاسیک)</option>
          </select>
        </div>
        <div class="field"><label>هستهٔ پردازنده</label><input class="input" type="number" min="1" max="128" id="w-cpu" value="${v.cpu_cores}" /></div>
        <div class="field"><label>حافظهٔ رم</label>
          <select class="select" id="w-ram">
            ${RAM_OPTIONS.map((o) => `<option value="${o}" ${Number(v.memory_mb) === o ? 'selected' : ''}>${fmtRam(o)}</option>`).join('')}
          </select>
        </div>
        <div class="field"><label>شتاب‌دهی</label>
          <select class="select" id="w-accel">
            <option value="auto" ${v.acceleration === 'auto' ? 'selected' : ''}>خودکار</option>
            <option value="tcg" ${v.acceleration === 'tcg' ? 'selected' : ''}>TCG (نرم‌افزاری — همیشه کار می‌کند)</option>
            <option value="kvm" ${v.acceleration === 'kvm' ? 'selected' : ''}>KVM (فقط لینوکس)</option>
            <option value="whpx" ${v.acceleration === 'whpx' ? 'selected' : ''}>WHPX (فقط ویندوز)</option>
            <option value="hvf" ${v.acceleration === 'hvf' ? 'selected' : ''}>HVF (فقط مک)</option>
          </select>
        </div>
        <div class="field"><label>کارت گرافیک مجازی (VGA)</label>
          <select class="select" id="w-vga">
            ${['std', 'virtio', 'qxl', 'none'].map((o) => `<option value="${o}" ${v.vga === o ? 'selected' : ''}>${o}</option>`).join('')}
          </select>
        </div>
        <div class="field"><label>ترتیب بوت</label>
          <select class="select" id="w-boot">
            <option value="auto" ${v.boot_order === 'auto' ? 'selected' : ''}>خودکار (ISO اول، بعد دیسک)</option>
            <option value="d" ${v.boot_order === 'd' ? 'selected' : ''}>اول CD-ROM</option>
            <option value="c" ${v.boot_order === 'c' ? 'selected' : ''}>اول دیسک سخت</option>
          </select>
        </div>
        <div class="field"><label>نمایش تصویر</label>
          <select class="select" id="w-display">
            <option value="default" ${v.display === 'default' ? 'selected' : ''}>پیش‌فرض QEMU</option>
            <option value="gtk" ${v.display === 'gtk' ? 'selected' : ''}>پنجرهٔ GTK</option>
            <option value="sdl" ${v.display === 'sdl' ? 'selected' : ''}>پنجرهٔ SDL</option>
          </select>
        </div>
        <div class="field"><label>فایل ISO (CD-ROM)</label>
          <div class="input-row">
            <input class="input ltr" dir="ltr" id="w-iso" value="${escapeHtml(v.iso_path)}" placeholder="مسیر فایل iso" spellcheck="false" />
            <button class="btn btn-ghost" id="w-iso-browse">انتخاب</button>
            <button class="btn btn-ghost" id="w-iso-clear" title="جدا کردن ISO"><span data-icon="x"></span></button>
          </div>
        </div>
        <div class="field"><label>پورت VNC</label><input class="input ltr" type="number" min="5900" max="5999" id="w-vnc-port" value="${v.vnc_port || 5900}" ${v.vnc ? '' : 'disabled'} /></div>
        <div class="field full">
          <label>سوییچ‌ها</label>
          <div class="radio-group">
            <label class="switch"><input type="checkbox" id="w-network" ${v.network ? 'checked' : ''} /><span class="track"></span><span class="switch-label">شبکه</span></label>
            <label class="switch"><input type="checkbox" id="w-audio" ${v.audio ? 'checked' : ''} /><span class="track"></span><span class="switch-label">صدا</span></label>
            <label class="switch"><input type="checkbox" id="w-tablet" ${v.usb_tablet ? 'checked' : ''} /><span class="track"></span><span class="switch-label">ماوس USB Tablet</span></label>
            <label class="switch"><input type="checkbox" id="w-vnc" ${v.vnc ? 'checked' : ''} /><span class="track"></span><span class="switch-label">اجرای بدون پنجره + VNC</span></label>
          </div>
        </div>
        <div class="field full"><label>پارامترهای اضافی QEMU (اختیاری)</label>
          <textarea class="textarea ltr" dir="ltr" id="w-extra" placeholder="-device ... -rtc ...">${escapeHtml(v.extra_args)}</textarea>
        </div>
      </div>

      <div class="field full">
        <label>درایوهای دیسک متصل</label>
        <div id="w-disk-list" style="display:flex;flex-direction:column;gap:8px"></div>
        <div class="input-row" style="margin-top:8px">
          <select class="select" id="w-existing-disk">
            <option value="">— افزودن دیسک موجود از کتابخانهٔ دیسک‌ها —</option>
            ${(S.disks || []).map((d) => `<option value="${escapeHtml(d.path)}">${escapeHtml(d.name)} (${d.info ? fmtBytes(d.info['virtual-size']) : '?'})</option>`).join('')}
          </select>
          <button class="btn btn-ghost" id="w-add-disk">افزودن</button>
          <button class="btn btn-ghost" id="w-toggle-new-disk"><span data-icon="plus"></span> ساخت دیسک جدید</button>
        </div>
        <div id="w-new-disk-form" class="hidden" style="margin-top:10px;border:1px dashed var(--border-strong);border-radius:10px;padding:12px">
          <div class="form-grid">
            <div class="field"><label>نام فایل دیسک</label><input class="input ltr" id="w-new-disk-name" value="${escapeHtml(v.name || 'disk')}" /></div>
            <div class="field"><label>حجم (GB)</label><input class="input" type="number" min="1" max="2048" id="w-new-disk-size" value="${v.disk_size_gb || 40}" /></div>
            <div class="field"><label>قالب</label>
              <select class="select" id="w-new-disk-format">
                <option value="qcow2">qcow2 (پیشنهادی)</option>
                <option value="raw">raw</option>
                <option value="vmdk">vmdk</option>
                <option value="vdi">vdi</option>
                <option value="vpc">vpc (vhd)</option>
                <option value="vhdx">vhdx</option>
              </select>
            </div>
            <div class="field"><label>پیش‌تخصیص</label>
              <select class="select" id="w-new-disk-prealloc">
                <option value="off">بدون پیش‌تخصیص (سریع، حجم واقعی کم)</option>
                <option value="metadata">metadata (qcow2)</option>
                <option value="full">کامل (کند ولی از قبل حجم می‌گیرد)</option>
              </select>
            </div>
          </div>
          <p class="modal-note" style="margin-top:8px">دیسک جدید در پوشهٔ داده‌های برنامه ساخته می‌شود و مستقیم به این ماشین متصل می‌شود.</p>
        </div>
      </div>

      <div class="field full">
        <label>پیش‌نمایش دستور اجرا</label>
        <div class="cmd-preview" id="w-cmd-preview">برای دیدن دستور اجرا، دکمهٔ «به‌روزرسانی پیش‌نمایش» را بزن.</div>
        <div style="display:flex;gap:8px;margin-top:8px">
          <button class="btn btn-ghost btn-sm" id="w-preview"><span data-icon="refresh"></span> به‌روزرسانی پیش‌نمایش</button>
        </div>
      </div>
    </div>
    <div class="modal-foot">
      <button class="btn btn-ghost" data-close>انصراف</button>
      <button class="btn btn-primary" id="w-save"><span data-icon="check"></span> ${editing ? 'ذخیرهٔ تغییرات' : 'ساخت ماشین'}</button>
    </div>`,
    { lg: true }
  );

  const modal = overlay.querySelector('.modal');

  let disks = (v.disks || []).map((d) => ({ ...d }));

  function renderDiskList() {
    const list = $('#w-disk-list', modal);
    if (!disks.length) {
      list.innerHTML = `<p class="modal-note" style="margin:0">هیچ دیسکی متصل نیست؛ یک دیسک موجود اضافه کن یا دیسک جدید بساز.</p>`;
      return;
    }
    list.innerHTML = disks
      .map(
        (d, index) => `
      <div class="disk-chip">
        <span data-icon="disk"></span>
        <span class="path" title="${escapeHtml(d.path)}">${escapeHtml(d.path)}</span>
        <select class="select" style="width:130px;padding:4px 8px" data-if="${index}">
          ${['virtio', 'ide', 'sata', 'scsi'].map((o) => `<option value="${o}" ${d.interface === o ? 'selected' : ''}>${o}</option>`).join('')}
        </select>
        <button class="icon-btn" data-remove="${index}" title="جدا کردن"><span data-icon="x"></span></button>
      </div>`
      )
      .join('');
    hydrateIcons(list);
    $$('[data-if]', list).forEach((sel) => {
      sel.addEventListener('change', () => {
        disks[Number(sel.dataset.if)].interface = sel.value;
      });
    });
    $$('[data-remove]', list).forEach((btn) => {
      btn.addEventListener('click', () => {
        disks.splice(Number(btn.dataset.remove), 1);
        renderDiskList();
      });
    });
  }
  renderDiskList();

  $('#w-toggle-new-disk', modal).addEventListener('click', () => {
    $('#w-new-disk-form', modal).classList.toggle('hidden');
  });

  $('#w-add-disk', modal).addEventListener('click', () => {
    const select = $('#w-existing-disk', modal);
    const path = select.value;
    if (!path) {
      toast('اول یک دیسک از فهرست انتخاب کن.', 'error');
      return;
    }
    if (disks.some((d) => d.path === path)) {
      toast('این دیسک قبلاً متصل شده است.', 'error');
      return;
    }
    const known = (S.disks || []).find((d) => d.path === path);
    const format = known && known.info && known.info.format ? known.info.format : (path.toLowerCase().endsWith('.raw') ? 'raw' : 'qcow2');
    disks.push({ path, format, interface: 'virtio' });
    renderDiskList();
  });

  $('#w-iso-browse', modal).addEventListener('click', async () => {
    try {
      // دسکتاپ: دیالوگ بومی — اندروید: انتخابگر فایل گوشی + آپلود به کتابخانه
      const path = await pickImagePath('.iso,.img,.raw,application/octet-stream');
      if (path) $('#w-iso', modal).value = path;
    } catch (error) {
      toast(String(error.message || error), 'error');
    }
  });
  $('#w-iso-clear', modal).addEventListener('click', () => {
    $('#w-iso', modal).value = '';
  });

  $('#w-vnc', modal).addEventListener('change', (e) => {
    $('#w-vnc-port', modal).disabled = !e.target.checked;
  });

  $$('[data-close]', modal).forEach((b) => b.addEventListener('click', close));

  function collectVm() {
    const collected = {
      ...(editing ? v : {}),
      name: $('#w-name', modal).value.trim(),
      os_type: $('#w-os', modal).value,
      machine: $('#w-machine', modal).value,
      cpu_cores: Math.max(1, Number($('#w-cpu', modal).value) || 1),
      memory_mb: Number($('#w-ram', modal).value) || 2048,
      acceleration: $('#w-accel', modal).value,
      vga: $('#w-vga', modal).value,
      boot_order: $('#w-boot', modal).value,
      display: $('#w-display', modal).value,
      iso_path: $('#w-iso', modal).value.trim() || null,
      vnc: $('#w-vnc', modal).checked,
      vnc_port: Number($('#w-vnc-port', modal).value) || 5900,
      network: $('#w-network', modal).checked,
      audio: $('#w-audio', modal).checked,
      usb_tablet: $('#w-tablet', modal).checked,
      extra_args: $('#w-extra', modal).value.trim(),
      disks,
      id: editing ? v.id : 0,
      disk_path: disks.length ? disks[0].path : '',
      disk_size_gb: Number(($('#w-new-disk-size', modal) || {}).value) || (v.disk_size_gb || 40),
    };
    return collected;
  }

  $('#w-preview', modal).addEventListener('click', async () => {
    const box = $('#w-cmd-preview', modal);
    try {
      const result = await api('preview_vm_args', { vm: collectVm() });
      box.textContent = 'qemu-system-x86_64 ' + (result.args || []).join(' ');
    } catch (error) {
      box.textContent = 'دستور قابل ساخت نیست: ' + String(error.message || error);
    }
  });

  $('#w-save', modal).addEventListener('click', async () => {
    const vmPayload = collectVm();
    if (!vmPayload.name) {
      toast('نام ماشین را وارد کن.', 'error');
      return;
    }
    if (!vmPayload.disks.length && $('#w-new-disk-form', modal).classList.contains('hidden')) {
      toast('حداقل یک دیسک متصل کن یا گزینهٔ «ساخت دیسک جدید» را باز کن.', 'error');
      return;
    }
    const payload = { vm: vmPayload };
    if (!$('#w-new-disk-form', modal).classList.contains('hidden')) {
      payload.create_disk = {
        name: $('#w-new-disk-name', modal).value.trim(),
        format: $('#w-new-disk-format', modal).value,
        size_gb: Number($('#w-new-disk-size', modal).value) || 40,
        preallocation: $('#w-new-disk-prealloc', modal).value,
      };
    }
    const saveBtn = $('#w-save', modal);
    saveBtn.disabled = true;
    try {
      const result = await api('save_vm', payload);
      close();
      S = await api('app_state');
      renderView(currentView);
      toast(editing ? 'تغییرات ذخیره شد.' : `ماشین «${result.id ? vmPayload.name : ''}» ساخته شد و آمادهٔ اجراست.`, 'success');
    } catch (error) {
      toast(String(error.message || error), 'error');
      saveBtn.disabled = false;
    }
  });
}

/* ─── گزارش اجرا (لاگ QEMU) ─── */

async function openLogModal(vm) {
  const { close, overlay } = openModal(
    `
    <div class="modal-head">
      <h3><span data-icon="list"></span> گزارش اجرای «${escapeHtml(vm.name)}»</h3>
      <button class="icon-btn" data-close><span data-icon="x"></span></button>
    </div>
    <div class="modal-body">
      <p class="modal-note" style="margin:0 0 8px">اگر ماشین بلافاصله خاموش می‌شود، علت واقعی معمولاً همین‌جاست. آخرین خط‌ها را از پایین بخوان.</p>
      <pre id="log-content" style="direction:ltr;text-align:left;max-height:320px;overflow:auto;background:var(--surface-2, rgba(127,127,127,.08));padding:12px;border-radius:10px;font-size:12px;line-height:1.6;white-space:pre-wrap;word-break:break-all">در حال خواندن…</pre>
      <div class="input-row" style="justify-content:flex-start;margin-top:10px">
        <button class="btn btn-ghost btn-sm" id="log-refresh"><span data-icon="reset"></span> تازه‌سازی</button>
        <button class="btn btn-ghost btn-sm" id="log-notepad"><span data-icon="external"></span> باز کردن در نوت‌پد</button>
      </div>
    </div>`,
    { lg: true }
  );
  const modal = overlay.querySelector('.modal');
  $$('[data-close]', modal).forEach((b) => b.addEventListener('click', close));

  async function refreshLog() {
    const box = $('#log-content', modal);
    try {
      const result = await api('read_log', { id: vm.id });
      box.textContent = (result.log || '').trim() || 'هنوز گزارشی ثبت نشده است.';
      box.scrollTop = box.scrollHeight;
    } catch (error) {
      box.textContent = String(error.message || error);
    }
  }
  $('#log-refresh', modal).addEventListener('click', refreshLog);
  $('#log-notepad', modal).addEventListener('click', async () => {
    try {
      await api('open_log', { id: vm.id });
    } catch (error) {
      toast(String(error.message || error), 'error');
    }
  });
  await refreshLog();
}

/* ─── اسنپ‌شات‌ها ─── */

async function openSnapshotsModal(vm) {
  const firstDisk = (vm.disks || [])[0];
  if (!firstDisk) {
    toast('این ماشین دیسکی ندارد.', 'error');
    return;
  }
  if ((firstDisk.format || '').toLowerCase() !== 'qcow2') {
    toast('اسنپ‌شات فقط برای دیسک‌های qcow2 امکان‌پذیر است.', 'error');
    return;
  }
  const { close, overlay } = openModal(
    `
    <div class="modal-head">
      <h3><span data-icon="camera"></span> اسنپ‌شات‌های «${escapeHtml(vm.name)}»</h3>
      <button class="icon-btn" data-close><span data-icon="x"></span></button>
    </div>
    <div class="modal-body">
      <p class="modal-note" style="margin:0">دیسک: <span class="ltr" style="direction:ltr">${escapeHtml(firstDisk.path)}</span></p>
      <div class="input-row">
        <input class="input" id="snap-tag" placeholder="نام اسنپ‌شات (یک کلمه، مثلاً before-update)" />
        <button class="btn btn-primary" id="snap-create"><span data-icon="plus"></span> ثبت اسنپ‌شات</button>
      </div>
      <div id="snap-list"><p class="modal-note">در حال خواندن…</p></div>
    </div>`,
    { sm: false }
  );
  const modal = overlay.querySelector('.modal');
  $$('[data-close]', modal).forEach((b) => b.addEventListener('click', close));

  async function refreshList() {
    try {
      const result = await api('vm_snapshots', { id: vm.id });
      const list = $('#snap-list', modal);
      const snaps = result.snapshots || [];
      if (!snaps.length) {
        list.innerHTML = '<p class="modal-note">هنوز اسنپ‌شاتی ثبت نشده است.</p>';
        return;
      }
      list.innerHTML = snaps
        .map(
          (s) => `
        <div class="snapshot-item">
          <span data-icon="camera"></span>
          <span class="snap-tag">${escapeHtml(s.tag)}</span>
          <span class="snap-meta">${escapeHtml(s.date || '')} — حجم: ${escapeHtml(s.size || '?')}</span>
          <button class="btn btn-ghost btn-sm" data-restore="${escapeHtml(s.tag)}">بازگردانی</button>
          <button class="btn btn-danger-ghost btn-sm" data-delete="${escapeHtml(s.tag)}">حذف</button>
        </div>`
        )
        .join('');
      hydrateIcons(list);
      $$('[data-restore]', list).forEach((btn) => {
        btn.addEventListener('click', () => snapshotAction('snapshot_restore', btn.dataset.restore, 'بازگردانی انجام شد؛ بوت بعدی از این نقطه شروع می‌شود.'));
      });
      $$('[data-delete]', list).forEach((btn) => {
        btn.addEventListener('click', () => snapshotAction('snapshot_delete', btn.dataset.delete, 'اسنپ‌شات حذف شد.'));
      });
    } catch (error) {
      $('#snap-list', modal).innerHTML = `<p class="modal-note">${escapeHtml(String(error.message || error))}</p>`;
    }
  }

  async function snapshotAction(cmd, tag, successMessage) {
    try {
      await api(cmd, { id: vm.id, tag });
      toast(successMessage, 'success');
      refreshList();
    } catch (error) {
      toast(String(error.message || error), 'error');
    }
  }

  $('#snap-create', modal).addEventListener('click', async () => {
    const tag = $('#snap-tag', modal).value.trim();
    if (!tag) {
      toast('نام اسنپ‌شات را وارد کن.', 'error');
      return;
    }
    await snapshotAction('snapshot_create', tag, 'اسنپ‌شات ثبت شد.');
    $('#snap-tag', modal).value = '';
  });

  refreshList();
}

/* ─────────────────────────── نمای اجرای ماشین (v86) ─────────────────────────── */

function v86BootOrderValue(value) {
  // مقادیر BootOrder موتور v86: خودکار=0، اول CD=0x123، اول هارد=0x132
  if (value === 'd') return 0x123;
  if (value === 'c') return 0x132;
  return 0;
}

async function v86ListImages() {
  try {
    const result = await api('v86_images');
    return result.images || [];
  } catch {
    return [];
  }
}

async function renderVmRun(root) {
  const launch = v86Launch;
  v86Launch = null;
  const machine = launch ? launch.machine : null;
  const images = await v86ListImages();
  const diskImages = images.filter((img) => img.kind === 'disk');
  const isoImages = images.filter((img) => img.kind === 'iso');

  // اگر از دکمهٔ «اجرا با v86» آمده‌ایم، پیکربندی ماشین را آماده کن
  const preset = machine
    ? {
        name: machine.name,
        memoryMb: Math.min(Math.max(Number(machine.memory_mb) || 128, 16), 1024),
        diskPath: (machine.disks || [])[0] ? machine.disks[0].path : '',
        isoPath: machine.iso_path || '',
        boot: machine.boot_order || 'auto',
      }
    : null;

  root.innerHTML = `
    <div class="card v86-info-card">
      <div class="card-head">
        <h3><span data-icon="cpu"></span> موتور v86 — شبیه‌ساز x86 داخل برنامه</h3>
        <span class="chip" id="v86-status-chip"><span class="dot"></span> خاموش</span>
      </div>
      <p class="modal-note" style="margin:0">
        در نسخهٔ اندروید، ماشین‌های مجازی با موتور <b>v86</b> (شبیه‌ساز x86 با WebAssembly) اجرا می‌شوند —
        بدون نیاز به نصب هیچ برنامهٔ اضافه‌ای. برای سیستم‌عامل‌های سبک مثل FreeDOS، Tiny Core، Alpine
        و ویندوزهای قدیمی (۹۵/۹۸/۲۰۰۰) مناسب است؛ سرعت اجرا از QEMU کمتر است و حداکثر رم ۱ گیگابایت.
      </p>
    </div>

    <div class="card">
      <div class="card-head"><h3><span data-icon="settings"></span> پیکربندی اجرا</h3></div>
      <div class="form-grid">
        <div class="field"><label>ماشین ذخیره‌شده</label>
          <select class="select" id="v86-machine">
            <option value="">— اجرای دستی (بدون ماشین) —</option>
            ${(S.machines || []).map((m) => `<option value="${m.id}" ${preset && preset.name === m.name ? 'selected' : ''}>${escapeHtml(m.name)}</option>`).join('')}
          </select>
        </div>
        <div class="field"><label>دیسک سخت (raw)</label>
          <select class="select" id="v86-disk">
            <option value="">— بدون دیسک —</option>
            ${diskImages.map((img) => `<option value="${escapeHtml(img.path)}" data-size="${img.size}" ${preset && preset.diskPath === img.path ? 'selected' : ''}>${escapeHtml(img.name)} (${fmtBytes(img.size)})</option>`).join('')}
          </select>
          ${isAndroid() ? `<button class="btn btn-ghost btn-sm" id="v86-add-disk" type="button" style="margin-top:8px"><span data-icon="plus"></span> انتخاب دیسک از حافظهٔ گوشی</button>` : ''}
        </div>
        <div class="field"><label>فایل ISO (CD-ROM)</label>
          <select class="select" id="v86-iso">
            <option value="">— بدون ISO —</option>
            ${isoImages.map((img) => `<option value="${escapeHtml(img.path)}" data-size="${img.size}" ${preset && preset.isoPath === img.path ? 'selected' : ''}>${escapeHtml(img.name)} (${fmtBytes(img.size)})</option>`).join('')}
          </select>
          ${isAndroid() ? `<button class="btn btn-ghost btn-sm" id="v86-add-iso" type="button" style="margin-top:8px"><span data-icon="disc"></span> انتخاب فایل ISO از حافظهٔ گوشی</button>` : ''}
        </div>
        <div class="field"><label>حافظهٔ رم</label>
          <select class="select" id="v86-ram">
            ${V86_RAM_OPTIONS.map((o) => `<option value="${o}" ${(preset ? preset.memoryMb : 128) === o ? 'selected' : ''}>${o} مگابایت</option>`).join('')}
          </select>
        </div>
        <div class="field"><label>ترتیب بوت</label>
          <select class="select" id="v86-boot">
            <option value="auto" ${(preset ? preset.boot : 'auto') === 'auto' ? 'selected' : ''}>خودکار</option>
            <option value="d" ${(preset ? preset.boot : '') === 'd' ? 'selected' : ''}>اول CD-ROM</option>
            <option value="c" ${(preset ? preset.boot : '') === 'c' ? 'selected' : ''}>اول دیسک سخت</option>
          </select>
        </div>
      </div>
      <div style="display:flex;gap:8px;margin-top:12px;flex-wrap:wrap">
        <button class="btn btn-primary" id="v86-start"><span data-icon="play"></span> اجرا</button>
        ${isAndroid() ? `<button class="btn btn-ghost" id="v86-upload-btn"><span data-icon="download"></span> افزودن فایل از گوشی (iso/img)</button>` : ''}
        <button class="btn btn-ghost" id="v86-newdisk-btn"><span data-icon="plus"></span> ساخت دیسک جدید</button>
      </div>
      <div id="v86-progress" class="progress hidden" style="margin-top:10px"><div class="progress-fill" id="v86-progress-fill"></div></div>
    </div>

    <div class="card">
      <div class="card-head"><h3><span data-icon="monitor"></span> نمایشگر ماشین مجازی</h3>
        <div style="display:flex;gap:6px;flex-wrap:wrap">
          <button class="btn btn-ghost btn-sm" id="v86-serial-toggle"><span data-icon="list"></span> سریال</button>
        </div>
      </div>
      <div id="v86-screen" class="v86-screen">
        <div style="white-space:pre;font:13px monospace;line-height:15px;color:#d6d6d6"></div>
        <canvas style="display:none"></canvas>
      </div>
      <div style="display:flex;gap:8px;margin-top:10px;flex-wrap:wrap">
        <button class="btn btn-ghost btn-sm" id="v86-stop" disabled><span data-icon="pause"></span> توقف</button>
        <button class="btn btn-ghost btn-sm" id="v86-resume" disabled><span data-icon="play"></span> ادامه</button>
        <button class="btn btn-ghost btn-sm" id="v86-reset" disabled><span data-icon="reset"></span> ریست</button>
        <button class="btn btn-danger-ghost btn-sm" id="v86-poweroff" disabled><span data-icon="stop"></span> خاموش</button>
      </div>
      <p class="modal-note" style="margin:8px 0 0">برای تایپ داخل ماشین، روی نمایشگر بزن (فوکوس کیبورد). ماوس وقتی فعال شود که سیستم‌عامل مهمان آن را بپذیرد.</p>
      <pre id="v86-serial" class="v86-serial hidden"></pre>
    </div>

    <div class="card">
      <div class="card-head"><h3><span data-icon="camera"></span> وضعیت‌های ذخیره‌شده</h3></div>
      <div class="input-row">
        <input class="input" id="v86-state-name" placeholder="نام وضعیت (مثلاً before-upgrade)" spellcheck="false" />
        <button class="btn btn-primary" id="v86-state-save"><span data-icon="download"></span> ذخیرهٔ وضعیت فعلی</button>
      </div>
      <div id="v86-state-list" style="margin-top:10px"><p class="modal-note" style="margin:0">در حال خواندن…</p></div>
    </div>`;

  hydrateIcons(root);

  const statusChip = $('#v86-status-chip', root);
  const setChip = (text, cls) => {
    statusChip.className = 'chip ' + (cls || '');
    statusChip.innerHTML = `<span class="dot"></span> ${escapeHtml(text)}`;
  };

  // ── پیکربندی انتخابی هنگام زدن دکمهٔ اجرا خوانده می‌شود
  function currentConfig() {
    const diskPath = $('#v86-disk', root).value;
    const isoPath = $('#v86-iso', root).value;
    const diskSize = Number($('#v86-disk', root).selectedOptions[0]?.dataset.size || 0);
    const isoSize = Number($('#v86-iso', root).selectedOptions[0]?.dataset.size || 0);
    return {
      memoryMb: Number($('#v86-ram', root).value) || 128,
      bootOrder: v86BootOrderValue($('#v86-boot', root).value),
      diskUrl: diskPath ? '/v86/image?name=' + encodeURIComponent(diskPath.split(/[\\\\/]/).pop()) : null,
      diskSize,
      isoUrl: isoPath ? '/v86/image?name=' + encodeURIComponent(isoPath.split(/[\\\\/]/).pop()) : null,
      isoSize,
      diskName: diskPath ? diskPath.split(/[\\\\/]/).pop() : null,
      isoName: isoPath ? isoPath.split(/[\\\\/]/).pop() : null,
    };
  }

  function wireControls() {
    const running = v86Handle && v86Handle.isRunning();
    $('#v86-stop', root).disabled = !running;
    $('#v86-reset', root).disabled = !running;
    $('#v86-poweroff', root).disabled = !v86Handle;
    $('#v86-resume', root).disabled = !v86Handle || running;
  }

  function setStatus(text, cls) {
    setChip(text, cls);
    wireControls();
  }

  async function startEmulator() {
    const cfg = currentConfig();
    if (!cfg.diskUrl && !cfg.isoUrl) {
      toast('یک دیسک یا فایل ISO انتخاب کن تا ماشین بوت شود.', 'error');
      return;
    }
    if (cfg.diskSize > 512 * 1024 * 1024) {
      toast('دیسک بزرگ‌تر از ۵۱۲ مگابایت ممکن است حافظهٔ گوشی را پر کند؛ ادامه می‌دهم ولی هشدار داده می‌شود.', 'warning');
    }
    const screen = $('#v86-screen', root);
    const serial = $('#v86-serial', root);
    serial.textContent = '';
    setChip('در حال بارگذاری…', '');
    v86LastConfig = cfg;
    const serialCallback = (byte) => {
      serial.textContent += String.fromCharCode(byte);
      if (serial.textContent.length > 20000) {
        serial.textContent = serial.textContent.slice(-12000);
      }
    };
    v86LastConfig = { ...cfg, onSerial: serialCallback };
    try {
      v86Handle = await PV86.start({
        screenContainer: screen,
        memoryMb: cfg.memoryMb,
        bootOrder: cfg.bootOrder,
        diskUrl: cfg.diskUrl,
        diskSize: cfg.diskSize,
        isoUrl: cfg.isoUrl,
        isoSize: cfg.isoSize,
        autostart: true,
        onStatus: (state) => {
          if (state === 'running') setStatus('در حال اجرا', 'running');
          else setStatus('متوقف', 'paused');
        },
        onSerial: serialCallback,
        onDownloadError: () => {
          toast('دانلود یکی از فایل‌های ماشین ناموفق بود.', 'error');
          setStatus('خطا', '');
        },
      });
      setStatus('در حال اجرا', 'running');
    } catch (error) {
      toast(String(error.message || error), 'error');
      setStatus('خطا', '');
    }
  }

  $('#v86-start', root).addEventListener('click', startEmulator);
  $('#v86-stop', root).addEventListener('click', async () => {
    if (v86Handle) await v86Handle.stop();
    setStatus('متوقف', 'paused');
  });
  $('#v86-resume', root).addEventListener('click', async () => {
    if (v86Handle) await v86Handle.run();
    setStatus('در حال اجرا', 'running');
  });
  $('#v86-reset', root).addEventListener('click', () => {
    if (v86Handle) v86Handle.restart();
  });
  $('#v86-poweroff', root).addEventListener('click', async () => {
    if (!v86Handle) return;
    const proceed = await confirmDialog({
      title: 'خاموش کردن ماشین',
      message: 'وضعیت فعلی ماشین از بین می‌رود. اگر می‌خواهی بعداً ادامه بدهی، اول «ذخیرهٔ وضعیت» را بزن.',
      okLabel: 'خاموش کن',
      onOk: async () => {
        await v86Handle.destroy();
        v86Handle = null;
        setStatus('خاموش', '');
      },
    });
    if (!proceed) return;
  });
  $('#v86-serial-toggle', root).addEventListener('click', () => {
    $('#v86-serial', root).classList.toggle('hidden');
  });

  // ── افزودن فایل از حافظهٔ گوشی (انتخابگر بومی اندروید / مرورگر) ──
  // در اندروید، importImageFromDevice رویکرد WebChromeClient.onShowFileChooser
  // را در MainActivity صدا می‌زند، فایل انتخاب‌شده را با پیشرفت زنده
  // به کتابخانهٔ برنامه آپلود می‌کند و صفحه را نوسازی می‌کند تا فایل جدید
  // در فهرست‌های دیسک و ISO ظاهر شود.
  const importAndRefresh = async (accept) => {
    try {
      const imported = await importImageFromDevice(accept);
      if (imported) renderView('vmrun');
    } catch (error) {
      toast(String(error.message || error), 'error');
    }
  };
  const uploadBtn = $('#v86-upload-btn', root);
  if (uploadBtn) uploadBtn.addEventListener('click', () => importAndRefresh('.iso,.img,.raw,application/octet-stream'));
  const addIsoBtn = $('#v86-add-iso', root);
  if (addIsoBtn) addIsoBtn.addEventListener('click', () => importAndRefresh('.iso,application/octet-stream'));
  const addDiskBtn = $('#v86-add-disk', root);
  if (addDiskBtn) addDiskBtn.addEventListener('click', () => importAndRefresh('.img,.raw,application/octet-stream'));

  // ── ساخت دیسک جدید از همین صفحه
  $('#v86-newdisk-btn', root).addEventListener('click', () => {
    openModal(
      `
      <div class="modal-head"><h3>ساخت دیسک جدید (raw)</h3></div>
      <div class="modal-body">
        <div class="form-grid">
          <div class="field"><label>نام فایل</label><input class="input ltr" id="vd-name" placeholder="my-disk" spellcheck="false" /></div>
          <div class="field"><label>حجم</label>
            <select class="select" id="vd-size">
              ${V86_DISK_MB_OPTIONS.map((o) => `<option value="${o}" ${o === 256 ? 'selected' : ''}>${o >= 1024 ? (o / 1024) + ' گیگابایت' : o + ' مگابایت'}</option>`).join('')}
            </select>
          </div>
        </div>
        <p class="modal-note" style="margin-top:8px">فایل به‌صورت کم‌حجم (sparse) ساخته می‌شود و فقط به اندازهٔ داده‌های واقعی فضا می‌گیرد.</p>
      </div>
      <div class="modal-foot">
        <button class="btn btn-ghost" data-close>انصراف</button>
        <button class="btn btn-primary" data-ok><span data-icon="check"></span> ساخت</button>
      </div>`,
      { sm: true }
    );
    const modal = $('#modal-root').lastElementChild;
    $('[data-close]', modal).addEventListener('click', () => modal.remove());
    $('[data-ok]', modal).addEventListener('click', async () => {
      const name = $('#vd-name', modal).value.trim();
      if (!name) {
        toast('نام فایل دیسک را وارد کن.', 'error');
        return;
      }
      try {
        await api('create_disk', { name, size_mb: Number($('#vd-size', modal).value) || 256, format: 'raw' });
        modal.remove();
        toast('دیسک ساخته شد.', 'success');
        renderView('vmrun');
      } catch (error) {
        toast(String(error.message || error), 'error');
      }
    });
  });

  // ── وضعیت‌های ذخیره‌شده
  async function refreshStates() {
    const listEl = $('#v86-state-list', root);
    try {
      const result = await api('v86_state_list');
      const states = result.states || [];
      if (!states.length) {
        listEl.innerHTML = '<p class="modal-note" style="margin:0">هنوز وضعیتی ذخیره نشده است. ماشین را اجرا کن، به نقطهٔ دلخواه برس و «ذخیرهٔ وضعیت» را بزن.</p>';
        return;
      }
      listEl.innerHTML = states
        .map(
          (st) => `
        <div class="snapshot-item">
          <span data-icon="camera"></span>
          <span class="snap-tag">${escapeHtml(String(st.name))}</span>
          <span class="snap-meta">${fmtBytes(st.size)} — ${fmtDate(st.modified)}</span>
          <button class="btn btn-ghost btn-sm" data-state-load="${escapeHtml(String(st.name))}">بازگردانی</button>
          <button class="btn btn-danger-ghost btn-sm" data-state-del="${escapeHtml(String(st.name))}">حذف</button>
        </div>`
        )
        .join('');
      hydrateIcons(listEl);
      $$('[data-state-load]', listEl).forEach((btn) => {
        btn.addEventListener('click', async () => {
          if (!v86LastConfig) {
            toast('اول یک ماشین با پیکربندی دلخواه اجرا کن؛ بازگردانی وضعیت به همان پیکربندی نیاز دارد.', 'error');
            return;
          }
          const name = btn.dataset.stateLoad;
          setChip('در حال بازگردانی…', '');
          try {
            const response = await fetch('/v86/state?name=' + encodeURIComponent(name));
            if (!response.ok) throw new Error('فایل وضعیت خوانده نشد.');
            const buffer = await response.arrayBuffer();
            const screen = $('#v86-screen', root);
            const serial = $('#v86-serial', root);
            serial.textContent = '';
            v86Handle = await PV86.restore(
              { config: { ...v86LastConfig, screenContainer: screen }, screenContainer: screen },
              buffer
            );
            setStatus('در حال اجرا', 'running');
            toast(`وضعیت «${name}» بازگردانی شد.`, 'success');
          } catch (error) {
            toast(String(error.message || error), 'error');
            setStatus('خطا', '');
          }
        });
      });
      $$('[data-state-del]', listEl).forEach((btn) => {
        btn.addEventListener('click', () => {
          const name = btn.dataset.stateDel;
          confirmDialog({
            title: 'حذف وضعیت ذخیره‌شده',
            message: `وضعیت «<b>${escapeHtml(name)}</b>» برای همیشه حذف می‌شود.`,
            okLabel: 'حذف کن',
            onOk: async () => {
              await api('v86_state_delete', { name });
              refreshStates();
              toast('وضعیت حذف شد.', 'success');
            },
          });
        });
      });
    } catch (error) {
      listEl.innerHTML = `<p class="modal-note" style="margin:0">${escapeHtml(String(error.message || error))}</p>`;
    }
  }
  refreshStates();

  $('#v86-state-save', root).addEventListener('click', async () => {
    if (!v86Handle) {
      toast('ماشین هنوز اجرا نشده است.', 'error');
      return;
    }
    const nameInput = $('#v86-state-name', root);
    let name = nameInput.value.trim().replace(/[^A-Za-z0-9._-]/g, '_') || ('state-' + new Date().toISOString().slice(0, 16).replace(/[:T]/g, '-'));
    setChip('در حال ذخیره…', '');
    try {
      const buffer = await v86Handle.saveState();
      const response = await fetch('/api/v86-state?name=' + encodeURIComponent(name), {
        method: 'POST',
        headers: { 'Content-Type': 'application/octet-stream' },
        body: buffer,
      });
      const json = await response.json();
      if (!json.ok) throw new Error(json.error || 'ذخیرهٔ وضعیت ناموفق بود.');
      toast(`وضعیت «${name}» (${fmtBytes(json.size)}) ذخیره شد.`, 'success');
      nameInput.value = '';
      refreshStates();
      setStatus('در حال اجرا', 'running');
    } catch (error) {
      toast(String(error.message || error), 'error');
      setStatus('در حال اجرا', 'running');
    }
  });

  wireControls();
}

/* ─────────────────────────── نمای دیسک‌ها ─────────────────────────── */

function renderDisks(root) {
  const disks = S.disks || [];
  const usedBy = (path) =>
    (S.machines || []).filter((m) => (m.disks || []).some((d) => d.path === path)).map((m) => m.name);

  root.innerHTML = `
    <div class="card">
      <div class="card-head"><h3><span data-icon="plus"></span> ساخت درایو دیسک جدید</h3></div>
      <div class="form-grid">
        <div class="field"><label>نام فایل دیسک</label><input class="input ltr" dir="ltr" id="d-name" placeholder="my-disk" spellcheck="false" /></div>
        <div class="field"><label>حجم (GB)</label><input class="input" type="number" min="1" max="2048" id="d-size" value="${(S.settings && S.settings.default_disk_gb) || 40}" /></div>
        <div class="field"><label>قالب</label>
          <select class="select" id="d-format">
            <option value="qcow2">qcow2 — کوانتومی، پیشنهادی QEMU</option>
            <option value="raw">raw — ساده و سازگار</option>
            <option value="vmdk">vmdk — VMware</option>
            <option value="vdi">vdi — VirtualBox</option>
            <option value="vpc">vpc (vhd) — Hyper-V</option>
            <option value="vhdx">vhdx — Hyper-V جدید</option>
          </select>
        </div>
        <div class="field"><label>پیش‌تخصیص فضای دیسک</label>
          <select class="select" id="d-prealloc">
            <option value="off">بدون پیش‌تخصیص (سریع)</option>
            <option value="metadata">فقط metadata (qcow2)</option>
            <option value="full">کامل (کند؛ فایل از اول به اندازهٔ کامل حجم می‌گیرد)</option>
          </select>
        </div>
      </div>
      <div style="display:flex;gap:10px;margin-top:14px;align-items:center">
        <button class="btn btn-primary" id="d-create"><span data-icon="check"></span> ساخت دیسک</button>
        <p class="modal-note" style="margin:0">دیسک‌ها در پوشهٔ داده‌های برنامه نگهداری می‌شوند و از «افزودن دیسک موجود» در ویزارد ماشین قابل اتصال هستند.</p>
      </div>
    </div>

    <div class="section-title">کتابخانهٔ درایوهای دیسک <span class="line"></span></div>
    ${disks.length ? `
    <div class="table-wrap">
      <table class="data">
        <thead><tr><th>نام</th><th>قالب</th><th>حجم مجازی</th><th>حجم واقعی روی دیسک</th><th>مصرف‌کننده</th><th></th></tr></thead>
        <tbody>
          ${disks.map((d) => {
            const info = d.info || {};
            const users = usedBy(d.path);
            return `
            <tr>
              <td>${escapeHtml(d.name)}</td>
              <td>${escapeHtml(info.format || '?')}</td>
              <td>${info['virtual-size'] ? fmtBytes(info['virtual-size']) : '?'}</td>
              <td>${info['actual-size'] ? fmtBytes(info['actual-size']) : '?'}</td>
              <td>${users.length ? escapeHtml(users.join('، ')) : '<span style="color:var(--muted)">—</span>'}</td>
              <td>
                <div class="row-actions">
                  <button class="btn btn-ghost btn-sm" data-disk-act="info" data-path="${escapeHtml(d.path)}"><span data-icon="info"></span> جزئیات</button>
                  <button class="btn btn-ghost btn-sm" data-disk-act="resize" data-path="${escapeHtml(d.path)}"><span data-icon="refresh"></span> افزایش حجم</button>
                  <button class="btn btn-danger-ghost btn-sm" data-disk-act="delete" data-path="${escapeHtml(d.path)}"><span data-icon="trash"></span></button>
                </div>
              </td>
            </tr>`;
          }).join('')}
        </tbody>
      </table>
    </div>` : `
    <div class="empty"><span data-icon="disk"></span><div>هنوز دیسکی ساخته نشده است.</div></div>`}
  `;

  $('#d-create', root).addEventListener('click', async () => {
    const name = $('#d-name', root).value.trim();
    const size = Number($('#d-size', root).value) || 0;
    const format = $('#d-format', root).value;
    const prealloc = $('#d-prealloc', root).value;
    if (!name) {
      toast('نام فایل دیسک را وارد کن.', 'error');
      return;
    }
    if (prealloc === 'full' && size >= 100) {
      const proceed = await confirmDialog({
        title: 'پیش‌تخصیص کامل',
        message: `ساخت دیسک ${size}GB با پیش‌تخصیص کامل ممکن است چند دقیقه طول بکشد و فایل بلافاصله ${size}GB فضا می‌گیرد. ادامه بدهم؟`,
        okLabel: 'ادامه',
        danger: false,
      });
      if (!proceed) return;
    }
    try {
      const result = await api('create_disk', { name, size_gb: size, format, preallocation: prealloc });
      S = await api('app_state');
      renderView(currentView);
      toast(`دیسک «${(result.created || '').split(/[\\\\/]/).pop()}» ساخته شد.`, 'success');
    } catch (error) {
      toast(String(error.message || error), 'error');
    }
  });

  $$('[data-disk-act]', root).forEach((btn) => {
    btn.addEventListener('click', async () => {
      const path = btn.dataset.path;
      const act = btn.dataset.diskAct;
      if (act === 'info') {
        try {
          const result = await api('disk_info', { path });
          const info = result.info || {};
          openModal(
            `
            <div class="modal-head"><h3>جزئیات دیسک</h3></div>
            <div class="modal-body">
              <div class="kv">
                ${[
                  ['مسیر فایل', path],
                  ['قالب', info.format || '?'],
                  ['حجم مجازی', info['virtual-size'] ? fmtBytes(info['virtual-size']) : '?'],
                  ['حجم واقعی', info['actual-size'] ? fmtBytes(info['actual-size']) : '?'],
                  ['اندازهٔ خوشه', info['cluster-size'] ? fmtBytes(info['cluster-size']) : null],
                  ['سازگار با QEMU', info['compat'] || null],
                  ['فایل‌ساز میزبان', info['filename'] ? '' : null],
                ].filter(([, v]) => v !== null).map(([k, v]) => `<div class="kv-row"><span class="k">${k}:</span><span class="v">${escapeHtml(v)}</span></div>`).join('')}
              </div>
            </div>
            <div class="modal-foot"><button class="btn btn-ghost" data-close>بستن</button></div>`,
            { sm: true }
          );
          const modal = $('#modal-root').lastElementChild;
          $('[data-close]', modal).addEventListener('click', () => modal.remove());
        } catch (error) {
          toast(String(error.message || error), 'error');
        }
      } else if (act === 'resize') {
        const { close, overlay } = openModal(
          `
          <div class="modal-head"><h3>افزایش حجم دیسک</h3></div>
          <div class="modal-body">
            <p class="modal-note ltr" style="margin:0">${escapeHtml(path)}</p>
            <div class="field"><label>چند گیگابایت اضافه شود؟</label><input class="input" type="number" min="1" max="2048" id="resize-gb" value="10" /></div>
            <p class="modal-note" style="margin:0">کاهش حجم انجام نمی‌شود تا داده‌ها آسیب نببینند.</p>
          </div>
          <div class="modal-foot">
            <button class="btn btn-ghost" data-close>انصراف</button>
            <button class="btn btn-primary" data-ok>افزودن</button>
          </div>`,
          { sm: true }
        );
        const modal = overlay.querySelector('.modal');
        $('[data-close]', modal).addEventListener('click', close);
        $('[data-ok]', modal).addEventListener('click', async () => {
          const addGb = Number($('#resize-gb', modal).value) || 0;
          try {
            await api('resize_disk', { path, add_gb: addGb });
            close();
            S = await api('app_state');
            renderView(currentView);
            toast(`حجم دیسک ${addGb} گیگابایت زیاد شد.`, 'success');
          } catch (error) {
            toast(String(error.message || error), 'error');
          }
        });
      } else if (act === 'delete') {
        const users = usedBy(path);
        confirmDialog({
          title: 'حذف دیسک',
          message: `فایل دیسک برای همیشه حذف می‌شود و همهٔ داده‌های داخلش از بین می‌رود!<br>${users.length ? `<br><b>دقت کن:</b> این دیسک به ماشین‌های «${escapeHtml(users.join('، '))}» متصل است.` : ''}`,
          okLabel: 'حذف کامل',
          onOk: async () => {
            await api('delete_disk', { path });
            S = await api('app_state');
            renderView(currentView);
            toast('دیسک حذف شد.', 'success');
          },
        });
      }
    });
  });
}

/* ─────────────────────────── نمای تنظیمات ─────────────────────────── */

function renderSettings(root) {
  const s = S.settings || {};
  const qemu = S.qemu || {};
  const dl = S.download || {};
  const update = S.update;

  root.innerHTML = `
    <div class="grid grid-cols-2" style="align-items:start">
      <div class="card">
        <div class="card-head"><h3><span data-icon="sun"></span> ظاهر برنامه</h3></div>
        <div class="field">
          <label>تم رنگی (پیش‌فرض: سفید)</label>
          <div class="radio-group" id="theme-group">
            <button class="radio-pill ${s.theme !== 'dark' ? 'active' : ''}" data-theme="light">سفید کامل — متن سیاه</button>
            <button class="radio-pill ${s.theme === 'dark' ? 'active' : ''}" data-theme="dark">تیره</button>
          </div>
          <p class="modal-note" style="margin:4px 0 0">تم سفید، پس‌زمینهٔ کاملاً سفید با متن سیاه است و با فونت Rooyin نمایش داده می‌شود.</p>
        </div>
      </div>

      <div class="card">
        <div class="card-head"><h3><span data-icon="cpu"></span> مقادیر پیش‌فرض ماشین جدید</h3></div>
        <div class="form-grid">
          <div class="field"><label>هستهٔ پردازنده</label><input class="input" type="number" min="1" max="128" id="s-cpu" value="${s.default_cpu || 2}" /></div>
          <div class="field"><label>رم (مگابایت)</label>
            <select class="select" id="s-ram">
              ${RAM_OPTIONS.map((o) => `<option value="${o}" ${Number(s.default_ram_mb) === o ? 'selected' : ''}>${fmtRam(o)}</option>`).join('')}
            </select>
          </div>
          <div class="field"><label>حجم دیسک پیش‌فرض (GB)</label><input class="input" type="number" min="1" max="2048" id="s-disk" value="${s.default_disk_gb || 40}" /></div>
          <div class="field"><label>بررسی خودکار آپدیت</label>
            <label class="switch" style="margin-top:6px"><input type="checkbox" id="s-updates" ${s.auto_check_updates ? 'checked' : ''} /><span class="track"></span><span class="switch-label">هنگام شروع برنامه، ریلیزهای گیت‌هاب چک شوند</span></label>
          </div>
        </div>
        <div style="margin-top:12px"><button class="btn btn-primary btn-sm" id="s-save-defaults"><span data-icon="check"></span> ذخیره</button></div>
      </div>

      ${isAndroid() ? `
      <div class="card">
        <div class="card-head"><h3><span data-icon="cpu"></span> موتور v86 (اندروید)</h3></div>
        <div class="kv" style="margin-bottom:12px">
          <div class="kv-row"><span class="k">موتور مجازی‌سازی:</span><span class="v" style="direction:rtl;text-align:right"><span class="chip running"><span class="dot"></span> v86 داخلی</span></span></div>
          <div class="kv-row"><span class="k">نیاز به نصب:</span><span class="v" style="direction:rtl;text-align:right">هیچ — موتور داخل خود برنامه است</span></div>
          <div class="kv-row"><span class="k">دیسک‌ها:</span><span class="v" style="direction:rtl;text-align:right">قالب raw در پوشهٔ داده‌های برنامه</span></div>
        </div>
        <p class="modal-note" style="margin:0">در اندروید نیازی به نصب QEMU نیست؛ ماشین‌ها در صفحهٔ «اجرای ماشین» با موتور v86 اجرا می‌شوند.</p>
      </div>
      ` : `
      <div class="card">
        <div class="card-head"><h3><span data-icon="settings"></span> موتور QEMU</h3></div>
        <div class="kv" style="margin-bottom:12px">
          <div class="kv-row"><span class="k">وضعیت:</span><span class="v" style="direction:rtl;text-align:right">${qemu.found ? '<span class="chip running"><span class="dot"></span> شناسایی شد</span>' : '<span class="chip"><span class="dot"></span> پیدا نشده</span>'}</span></div>
          ${qemu.found ? `<div class="kv-row"><span class="k">مسیر فعلی:</span><span class="v">${escapeHtml(qemu.path)}</span></div>` : ''}
          ${qemu.version ? `<div class="kv-row"><span class="k">نسخه:</span><span class="v">${escapeHtml(qemu.version)}</span></div>` : ''}
          <div class="kv-row"><span class="k">qemu-img:</span><span class="v" style="direction:rtl;text-align:right">${qemu.img_found ? 'موجود است' : 'پیدا نشد'}</span></div>
        </div>
        <div class="field">
          <label>تغییر مسیر QEMU</label>
          <div class="input-row">
            <input class="input ltr" dir="ltr" id="s-qemu-path" placeholder="مسیر qemu-system-x86_64 یا پوشهٔ bin" spellcheck="false" />
            <button class="btn btn-ghost" id="s-qemu-browse">انتخاب</button>
            <button class="btn btn-primary" id="s-qemu-verify">بررسی و ذخیره</button>
          </div>
          <div style="display:flex;gap:8px;margin-top:8px">
            <button class="btn btn-ghost btn-sm" id="s-qemu-rescan"><span data-icon="refresh"></span> جست‌وجوی خودکار سیستم</button>
            ${S.os === 'windows' ? `<button class="btn btn-ghost btn-sm" id="s-qemu-page"><span data-icon="external"></span> صفحهٔ دانلود QEMU</button>` : ''}
          </div>
        </div>
        ${S.os === 'windows' && dl.state && dl.state !== 'idle' && dl.state !== 'ready' ? `
        <div style="margin-top:14px;border-top:1px solid var(--border);padding-top:12px">
          <label>وضعیت دانلود نصاب QEMU</label>
          <p class="modal-note" style="margin:2px 0 8px">${escapeHtml(dl.message || '')}</p>
          ${dl.state === 'downloading' ? `
          <div class="progress"><div class="progress-fill" style="width:${dl.total ? Math.min(100, Math.round((dl.received / dl.total) * 100)) : 5}%"></div></div>
          <p class="modal-note ltr" style="margin-top:6px">${(dl.received / 1048576).toFixed(1)} / ${((dl.total || 0) / 1048576).toFixed(1)} MB</p>` : ''}
          <div style="display:flex;gap:8px;margin-top:10px">
            <button class="btn btn-ghost btn-sm" id="s-qemu-download"><span data-icon="download"></span> دانلود دوبارهٔ نصاب</button>
            ${dl.state === 'installing' ? `<button class="btn btn-ghost btn-sm" id="s-qemu-run"><span data-icon="play"></span> اجرای نصاب</button>` : ''}
          </div>
        </div>` : ''}
      </div>
      `}

      <div class="card">
        <div class="card-head"><h3><span data-icon="download"></span> آپدیت برنامه</h3></div>
        <div class="kv">
          <div class="kv-row"><span class="k">نسخهٔ نصب‌شده:</span><span class="v" style="direction:rtl;text-align:right">v${escapeHtml(S.version)}</span></div>
          ${update && update.state === 'ok' ? `
            <div class="kv-row"><span class="k">آخرین ریلیز:</span><span class="v" style="direction:rtl;text-align:right">${escapeHtml(update.release_name || '')} ${update.has_update ? `<span class="badge-update">نسخهٔ ${escapeHtml(update.latest_version)} موجود است</span>` : '(به‌روز هستی)'}</span></div>
            <div class="kv-row"><span class="k">زمان بررسی:</span><span class="v" style="direction:rtl;text-align:right">${fmtDate(update.checked_at)}</span></div>
          ` : update && update.state === 'error' ? `
            <div class="kv-row"><span class="k">بررسی قبلی:</span><span class="v" style="direction:rtl;text-align:right">ناموفق — ${escapeHtml(update.message || '')}</span></div>
          ` : ''}
        </div>
        <div style="display:flex;gap:8px;margin-top:14px;flex-wrap:wrap">
          <button class="btn btn-primary btn-sm" id="s-check-update"><span data-icon="refresh"></span> بررسی آپدیت الان</button>
          <button class="btn btn-ghost btn-sm" id="s-open-releases"><span data-icon="external"></span> صفحهٔ ریلیزها</button>
        </div>
        ${update && update.has_update && update.notes ? `<div class="cmd-preview" style="margin-top:12px;max-height:150px">${escapeHtml(update.notes)}</div>` : ''}
      </div>
    </div>`;

  // theme
  $$('#theme-group .radio-pill', root).forEach((pill) => {
    pill.addEventListener('click', () => setTheme(pill.dataset.theme));
  });

  // defaults
  $('#s-save-defaults', root).addEventListener('click', async () => {
    try {
      const settings = {
        ...s,
        default_cpu: Math.max(1, Number($('#s-cpu', root).value) || 1),
        default_ram_mb: Number($('#s-ram', root).value) || 2048,
        default_disk_gb: Math.max(1, Number($('#s-disk', root).value) || 40),
        auto_check_updates: $('#s-updates', root).checked,
      };
      await api('save_settings', { settings });
      S = await api('app_state');
      toast('تنظیمات ذخیره شد.', 'success');
      renderView('settings');
    } catch (error) {
      toast(String(error.message || error), 'error');
    }
  });

  // qemu path (desktop builds only — Android uses the built-in v86 engine)
  if (isAndroid()) {
    // این اتصال‌ها فقط در نسخهٔ دسکتاپ معنا دارند
  } else {
  $('#s-qemu-browse', root).addEventListener('click', async () => {
    try {
      const result = await api('pick_path', { kind: 'folder' });
      if (result.path) $('#s-qemu-path', root).value = result.path;
    } catch (error) {
      toast(String(error.message || error), 'error');
    }
  });
  $('#s-qemu-verify', root).addEventListener('click', async () => {
    const path = $('#s-qemu-path', root).value.trim();
    if (!path) {
      toast('مسیر را وارد کن یا انتخاب کن.', 'error');
      return;
    }
    try {
      await api('set_qemu_path', { path });
      S = await api('app_state');
      renderView('settings');
      toast('مسیر QEMU ذخیره شد.', 'success');
    } catch (error) {
      toast(String(error.message || error), 'error');
    }
  });
  $('#s-qemu-rescan', root).addEventListener('click', async () => {
    try {
      await apiRaw('unlock_check');
      S = await api('app_state');
      renderView('settings');
      toast(S.qemu.found ? 'QEMU پیدا شد.' : 'QEMU روی سیستم پیدا نشد.', S.qemu.found ? 'success' : 'error');
    } catch (error) {
      toast(String(error.message || error), 'error');
    }
  });
  const qemuPage = $('#s-qemu-page', root);
  if (qemuPage) qemuPage.addEventListener('click', () => api('open_installer_page').catch(() => {}));
  const downloadBtn = $('#s-qemu-download', root);
  if (downloadBtn) {
    downloadBtn.addEventListener('click', async () => {
      try {
        await api('download_qemu');
        toast('دانلود آغاز شد؛ وضعیت را در همین بخش ببین.', 'success');
        renderView('settings');
      } catch (error) {
        toast(String(error.message || error), 'error');
      }
    });
  }
  const runBtn = $('#s-qemu-run', root);
  if (runBtn) {
    runBtn.addEventListener('click', async () => {
      try {
        await api('launch_installer');
        toast('نصاب اجرا شد.', 'success');
      } catch (error) {
        toast(String(error.message || error), 'error');
      }
    });
  }
  } // end desktop-only qemu bindings

  // updates
  $('#s-check-update', root).addEventListener('click', async () => {
    const btn = $('#s-check-update', root);
    btn.disabled = true;
    try {
      S = await api('check_updates');
      toast('بررسی انجام شد.', 'success');
      renderView('settings');
      renderUpdateBanner();
    } catch (error) {
      toast(String(error.message || error), 'error');
      btn.disabled = false;
    }
  });
  $('#s-open-releases', root).addEventListener('click', () => {
    const url = (S.update && S.update.url) || S.releases_url;
    api('open_url', { url }).catch(() => {});
  });
}

/* ─────────────────────────── نمای درباره ─────────────────────────── */

function renderAbout(root) {
  const update = S.update;
  root.innerHTML = `
    <div class="card">
      <div class="about-hero">
        <img src="/icon.png" alt="PersianVM" />
        <div>
          <h3>PersianVM <span class="brand-version">v${escapeHtml(S.version)}</span></h3>
          <p>اولین برنامهٔ ماشین مجازی ایرانی — یک رابط ساده و فارسی روی موتور قدرتمند QEMU</p>
        </div>
      </div>
      <p style="color:var(--muted);font-size:12.5px">
        PersianVM خودش هایپروایزر نیست؛ ماشین‌ها را با QEMU اجرا می‌کند. پروفایل‌ها، دیسک‌ها و تنظیمات
        در پوشهٔ دادهٔ کاربر ذخیره می‌شوند و رابط کاربری به‌صورت WebView (HTML/CSS/JS) اجرا می‌شود.
      </p>
      <div style="display:flex;gap:8px;flex-wrap:wrap;margin-top:10px">
        <button class="btn btn-ghost btn-sm" data-about="releases"><span data-icon="external"></span> ریلیزهای گیت‌هاب</button>
        <button class="btn btn-ghost btn-sm" data-about="rubika"><span data-icon="globe"></span> کانال روبیکا</button>
        <button class="btn btn-ghost btn-sm" data-about="data"><span data-icon="folder"></span> پوشهٔ داده‌ها</button>
        <button class="btn btn-ghost btn-sm" data-about="check"><span data-icon="refresh"></span> بررسی آپدیت</button>
      </div>
    </div>

    ${update && update.state === 'ok' ? `
    <div class="section-title">وضعیت نسخه <span class="line"></span></div>
    <div class="card">
      ${update.has_update ? `
        <p style="margin:0 0 8px">نسخهٔ جدید <b>${escapeHtml(update.latest_version)}</b> منتشر شده (فعلی: ${escapeHtml(update.current_version)}).</p>
        <div style="display:flex;gap:8px;flex-wrap:wrap;margin-bottom:10px">
          <button class="btn btn-primary btn-sm" data-about="open-update"><span data-icon="download"></span> مشاهدهٔ ریلیز جدید</button>
          ${(update.assets || []).map((a) => `<button class="btn btn-ghost btn-sm" data-asset="${escapeHtml(a.url)}"><span data-icon="download"></span> ${escapeHtml(a.name)}</button>`).join('')}
        </div>
      ` : '<p style="margin:0">نسخهٔ تو به‌روز است. آخرین ریلیز: ' + escapeHtml(update.release_name || '') + '</p>'}
      ${update.notes ? `<div class="cmd-preview" style="margin-top:10px">${escapeHtml(update.notes)}</div>` : ''}
    </div>` : ''}

    ${isAndroid() ? `
    <div class="section-title">راهنمای نسخهٔ اندروید <span class="line"></span></div>
    <div class="card">
      <p style="margin:0 0 10px">در نسخهٔ اندروید، موتور مجازی‌سازی <b>v86</b> (شبیه‌ساز x86 با WebAssembly) داخل خود برنامه است و نیازی به نصب چیزی نیست.
      ماشین‌ها را از صفحهٔ «اجرای ماشین» یا دکمهٔ «اجرا با v86» روشن کن:
      دیسک‌های raw کوچک (۶۴ تا ۲۵۶ مگابایت) و ISOهای سبک مثل FreeDOS و Tiny Core بهترین نتیجه را می‌دهند؛
      ویندوزهای قدیمی هم بوت می‌شوند ولی کند هستند.</p>
      <p style="margin:0">وضعیت کامل ماشین (RAM) را می‌توانی با «ذخیرهٔ وضعیت» ذخیره و بعداً با «بازگردانی» ادامه بدهی.</p>
    </div>
    ` : `
    <div class="section-title">راهنمای نسخهٔ لینوکس <span class="line"></span></div>
    <div class="card">
      <p style="margin:0 0 10px">در نسخهٔ لینوکس، PersianVM هرگز QEMU را دانلود نمی‌کند. باید خودت QEMU را نصب کنی و مسیرش را در صفحهٔ ورود بدهی؛
      تا آن موقع برنامه باز نمی‌شود:</p>
      <pre class="gate-code ltr">sudo apt update
sudo apt install qemu-system-x86 qemu-utils</pre>
      <button class="btn btn-ghost btn-sm" data-about="qemu-page" style="margin-top:10px"><span data-icon="external"></span> راهنمای رسمی نصب QEMU</button>
    </div>
    `}`;

  $$('[data-about]', root).forEach((btn) => {
    btn.addEventListener('click', async () => {
      const act = btn.dataset.about;
      try {
        if (act === 'releases') await api('open_url', { url: S.releases_url });
        else if (act === 'rubika') await api('open_url', { url: S.rubika_url });
        else if (act === 'data') await api('open_data_dir');
        else if (act === 'qemu-page') await api('open_installer_page');
        else if (act === 'open-update') await api('open_url', { url: update.url });
        else if (act === 'check') {
          S = await api('check_updates');
          renderView('about');
          renderUpdateBanner();
        }
      } catch (error) {
        toast(String(error.message || error), 'error');
      }
    });
  });
  $$('[data-asset]', root).forEach((btn) => {
    btn.addEventListener('click', () => {
      api('open_url', { url: btn.dataset.asset }).catch(() => {});
    });
  });
}

/* ─────────────────────────── شروع ─────────────────────────── */

window.addEventListener('DOMContentLoaded', async () => {
  hydrateIcons(document);
  bindGate();
  try {
    S = await api('app_state');
  } catch (error) {
    document.body.innerHTML =
      '<div style="display:flex;height:100vh;align-items:center;justify-content:center;color:#667085;font-family:Tahoma">ارتباط با موتور برنامه برقرار نشد: ' +
      escapeHtml(String(error.message || error)) +
      '</div>';
    return;
  }
  applyTheme(S.settings && S.settings.theme);
  if (S.locked) {
    showGate();
    // poll until unlocked
    setInterval(async () => {
      if (!S || !S.locked || document.hidden) return;
      try {
        const next = await api('app_state');
        S = next;
        if (!S.locked) {
          enterApp();
        } else {
          updateGateStatus();
        }
      } catch {
        /* ignore */
      }
    }, 2000);
  } else {
    enterApp();
  }
});
