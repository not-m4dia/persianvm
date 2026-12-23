/* ═══════════════════════════════════════════════════════════════════════════
   PersianVM — v86 engine glue (window.PV86)
   The v86 x86 emulator (WebAssembly, BSD-2 licensed) is loaded lazily from
   /v86/libv86.js and driven from the «اجرای ماشین» view in app.js.
   Only one emulator instance is alive at a time (window.PV86.getActive()).
   ═══════════════════════════════════════════════════════════════════════════ */
'use strict';

window.PV86 = (function () {
  let libPromise = null;
  let active = null; // current emulator handle

  function ensureLib() {
    if (window.V86) return Promise.resolve();
    if (!libPromise) {
      libPromise = new Promise((resolve, reject) => {
        const script = document.createElement('script');
        script.src = '/v86/libv86.js';
        script.onload = () => resolve();
        script.onerror = () => {
          libPromise = null;
          reject(new Error('بارگذاری موتور v86 ناموفق بود.'));
        };
        document.head.appendChild(script);
      });
    }
    return libPromise;
  }

  /**
   * Boot (or re-create) the emulator.
   * opts = {
   *   screenContainer, memoryMb, bootOrder,
   *   diskUrl, diskSize, isoUrl, isoSize,
   *   autostart, onStatus, onSerial, onProgress, onDownloadError, onMouse
   * }
   * Returns a handle with stop/run/restart/saveState/restoreState/isRunning.
   */
  async function start(opts) {
    await ensureLib();
    if (active) {
      try { await active.emulator.destroy(); } catch (e) { /* ignore */ }
      active = null;
    }

    const config = {
      wasm_path: '/v86/v86.wasm',
      memory_size: (opts.memoryMb || 128) * 1024 * 1024,
      vga_memory_size: 8 * 1024 * 1024,
      screen_container: opts.screenContainer,
      bios: { url: '/v86/seabios.bin' },
      vga_bios: { url: '/v86/vgabios.bin' },
      boot_order: opts.bootOrder || 0, // 0 = auto, 0x123 = CD first, 0x132 = HDD first
      autostart: opts.autostart !== false,
    };
    if (opts.diskUrl) {
      config.hda = { url: opts.diskUrl, size: opts.diskSize, async: false };
    }
    if (opts.isoUrl) {
      config.cdrom = { url: opts.isoUrl, size: opts.isoSize, async: false };
    }

    const emulator = new V86(config);
    const handle = { emulator, config: opts };

    handle.stop = async () => {
      try { await emulator.stop(); } catch (e) { /* ignore */ }
    };
    handle.run = async () => { try { await emulator.run(); } catch (e) { /* ignore */ } };
    handle.restart = () => { try { emulator.restart(); } catch (e) { /* ignore */ } };
    handle.isRunning = () => { try { return emulator.is_running(); } catch (e) { return false; } };
    handle.saveState = () => emulator.save_state();
    handle.restoreState = (buffer) => emulator.restore_state(buffer);
    handle.destroy = async () => {
      try { await emulator.destroy(); } catch (e) { /* ignore */ }
      if (active === handle) active = null;
    };

    if (opts.onStatus) {
      emulator.add_listener('emulator-started', () => opts.onStatus('running'));
      emulator.add_listener('emulator-stopped', () => opts.onStatus('stopped'));
    }
    if (opts.onSerial) {
      emulator.add_listener('serial0-output-byte', (byte) => opts.onSerial(byte));
    }
    if (opts.onProgress) {
      emulator.add_listener('download-progress', (info) => opts.onProgress(info));
    }
    if (opts.onDownloadError) {
      emulator.add_listener('download-error', (info) => opts.onDownloadError(info));
    }
    if (opts.onMouse) {
      emulator.add_listener('mouse-enable', (enabled) => opts.onMouse(enabled));
    }

    active = handle;
    return handle;
  }

  /**
   * Re-create the emulator with the same configuration as `handle`, restore a
   * saved state buffer into it and resume execution.
   */
  async function restore(handle, stateBuffer) {
    await ensureLib();
    if (active && active !== handle) {
      try { await active.emulator.destroy(); } catch (e) { /* ignore */ }
    }
    const prev = handle.config;
    const config = {
      wasm_path: '/v86/v86.wasm',
      memory_size: (prev.memoryMb || 128) * 1024 * 1024,
      vga_memory_size: 8 * 1024 * 1024,
      screen_container: prev.screenContainer,
      bios: { url: '/v86/seabios.bin' },
      vga_bios: { url: '/v86/vgabios.bin' },
      boot_order: prev.bootOrder || 0,
      autostart: false,
    };
    if (prev.diskUrl) config.hda = { url: prev.diskUrl, size: prev.diskSize, async: false };
    if (prev.isoUrl) config.cdrom = { url: prev.isoUrl, size: prev.isoSize, async: false };
    const emulator = new V86(config);
    handle.emulator = emulator;
    handle.stop = async () => { try { await emulator.stop(); } catch (e) { /* ignore */ } };
    handle.run = async () => { try { await emulator.run(); } catch (e) { /* ignore */ } };
    handle.restart = () => { try { emulator.restart(); } catch (e) { /* ignore */ } };
    handle.isRunning = () => { try { return emulator.is_running(); } catch (e) { return false; } };
    handle.saveState = () => emulator.save_state();
    handle.restoreState = (buffer) => emulator.restore_state(buffer);
    if (prev.onStatus) {
      emulator.add_listener('emulator-started', () => prev.onStatus('running'));
      emulator.add_listener('emulator-stopped', () => prev.onStatus('stopped'));
    }
    if (prev.onSerial) {
      emulator.add_listener('serial0-output-byte', (byte) => prev.onSerial(byte));
    }
    if (prev.onMouse) {
      emulator.add_listener('mouse-enable', (enabled) => prev.onMouse(enabled));
    }
    // restore_state needs the emulator fully initialized (wasm + BIOS loaded);
    // wait for the emulator-loaded event before feeding it the state buffer.
    await new Promise((resolve) => {
      let settled = false;
      const done = () => {
        if (!settled) {
          settled = true;
          resolve();
        }
      };
      emulator.add_listener('emulator-loaded', done);
      setTimeout(done, 20000);
    });
    await emulator.restore_state(stateBuffer);
    active = handle;
    await emulator.run();
    return handle;
  }

  function getActive() {
    return active;
  }

  return { ensureLib, start, restore, getActive };
})();
