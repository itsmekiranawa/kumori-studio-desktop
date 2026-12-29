/* ========================================================================
       0. CUSTOM TITLEBAR & WINDOW CONTROLS (TAURI NATIVE)
       ======================================================================== */
    (function setupCustomTitlebar() {
      const invoke = window.__TAURI__?.core?.invoke;
      if (!invoke) return;

      document.documentElement.classList.add('is-tauri-win');
      document.body.classList.add('is-tauri-win');

      const winControls = document.getElementById('winControls');
      const titlebar = document.getElementById('titlebar');
      winControls.classList.remove('hidden');
      winControls.classList.add('flex');

      async function syncMaximizedState() {
        try {
          const isMax = await invoke('win_is_maximized');
          document.body.classList.toggle('is-maximized', !!isMax);
        } catch (_) {}
      }

      async function handleToggleMax() {
        try {
          const isMax = await invoke('win_toggle_maximize');
          if (typeof isMax === 'boolean') {
            document.body.classList.toggle('is-maximized', isMax);
          } else {
            syncMaximizedState();
          }
        } catch (_) {}
      }

      syncMaximizedState();
      let maxSyncTimer = null;
      window.addEventListener('resize', () => {
        clearTimeout(maxSyncTimer);
        maxSyncTimer = setTimeout(syncMaximizedState, 80);
      });

      titlebar.addEventListener('mousedown', (e) => {
        if (e.button !== 0) return;
        if (e.target.closest('button, input, select, a')) return;
        invoke('win_start_drag');
      });

      titlebar.addEventListener('dblclick', (e) => {
        if (e.target.closest('button, input, select, a')) return;
        handleToggleMax();
      });

      document.getElementById('winMinBtn').addEventListener('click', () => invoke('win_minimize'));
      document.getElementById('winMaxBtn').addEventListener('click', handleToggleMax);
      document.getElementById('winCloseBtn').addEventListener('click', () => invoke('win_close'));
    })();

    /* ========================================================================
       1. STATE & CONFIGURATION
       ======================================================================== */
    const FONT_FAMILIES = {
      default:   { label: 'Default (Inter / Noto Sans JP)', css: '"Noto Sans JP", "Inter", sans-serif' },
      monograph: { label: 'Monograph',                      css: '"Monograph", "Space Mono", "Noto Sans JP", monospace' },
      jetbrains: { label: 'JetBrains Mono',                 css: '"JetBrains Mono", "Noto Sans JP", monospace' },
      iosevka:   { label: 'Iosevka',                        css: '"Iosevka", "Iosevka Web", "Noto Sans JP", monospace' },
      shippori:  { label: 'Shippori Mincho',                css: '"Shippori Mincho", "Noto Sans JP", serif' },
      zenmaru:   { label: 'Zen Maru Gothic',                css: '"Zen Maru Gothic", "Noto Sans JP", sans-serif' },
    };

    function getCanvasFontCSS(key) {
      return (FONT_FAMILIES[key] || FONT_FAMILIES.default).css;
    }

    function buildCanvasFont(baseWeight, sizePx, fontKey, isBold, isItalic) {
      const weight = isBold ? Math.min(900, Math.max(700, baseWeight + 200)) : baseWeight;
      const style = isItalic ? 'italic ' : '';
      return `${style}${weight} ${sizePx}px ${getCanvasFontCSS(fontKey)}`;
    }

    function withAssetFX(targetCtx, fx, resScale, drawFn) {
      const hasShadow = !!fx.fxShadow;
      const hasGlow = !!fx.fxGlow;
      if (!hasShadow && !hasGlow) {
        drawFn();
        return;
      }
      const blur = Math.max(2, (fx.fxPower || 18) * resScale);
      if (hasShadow) {
        targetCtx.save();
        targetCtx.shadowColor = fx.darkCanvas ? 'rgba(0, 0, 0, 0.72)' : 'rgba(20, 23, 28, 0.38)';
        targetCtx.shadowBlur = blur;
        targetCtx.shadowOffsetX = 0;
        targetCtx.shadowOffsetY = Math.max(2, blur * 0.35);
        drawFn();
        targetCtx.restore();
      }
      if (hasGlow) {
        targetCtx.save();
        targetCtx.shadowColor = fx.fxGlowColor || '#8DA2B5';
        targetCtx.shadowBlur = blur * 1.25;
        targetCtx.shadowOffsetX = 0;
        targetCtx.shadowOffsetY = 0;
        drawFn();
        targetCtx.restore();
      }
    }

    function drawStyledCanvasText(targetCtx, text, x, y, fontSize, fx, resScale, extraSpacingPx = 0) {
      const totalSpace = ((fx.textSpacing || 0) + extraSpacingPx) * resScale;
      if ('letterSpacing' in targetCtx) {
        targetCtx.letterSpacing = `${totalSpace.toFixed(1)}px`;
      }
      if (fx.textStroke) {
        targetCtx.save();
        targetCtx.lineJoin = 'round';
        targetCtx.miterLimit = 2;
        targetCtx.lineWidth = Math.max(2, fontSize * 0.09);
        targetCtx.strokeStyle = fx.textStrokeColor || '#14171C';
        targetCtx.strokeText(text, x, y);
        targetCtx.restore();
      }
      targetCtx.fillText(text, x, y);
      if ('letterSpacing' in targetCtx) {
        targetCtx.letterSpacing = '0px';
      }
    }

    const FONT_DROPDOWN_OPTIONS = Object.keys(FONT_FAMILIES).map((k) => ({
      value: k,
      label: FONT_FAMILIES[k].label,
      fontCSS: FONT_FAMILIES[k].css,
    }));

    const state = {
      style: 'bars',        // 'bars' | 'wave' | 'circle'
      ratio: '16:9',        // '16:9' | '9:16' | '1:1'
      resolution: 1080,     // 720 (HD) | 1080 (FHD) | 2160 (4K UHD)
      fps: 30,              // 24 | 30 | 60 (capped at 60 FPS)
      videoBitrate: 8_000_000, // bps
      audioBitrate: 192_000,   // bps
      darkCanvas: false,
      showFrame: true,    // Controls foreground ink: false = dark ink (#2B303A), true = light ink (#F7F6F2)
      bgColor: '#F7F6F2',
      bgImage: null,        // HTMLImageElement when custom background uploaded
      bgBlur: 0,            // px (0 - 24)
      bgDim: 30,            // % (0 - 80)
      sensitivity: 1.0,
      smoothing: 0.80,      // 0.00 - 0.95
      minFreq: 40,          // Hz (20 - 4000)
      maxFreq: 8000,        // Hz (500 - 20000)
      eqBands: [1.0, 1.0, 1.0, 1.0, 1.0], // 5-Band EQ multipliers: 60Hz, 250Hz, 1kHz, 4kHz, 12kHz
      waveWidth: 64,        // % of canvas width (25 - 95)
      waveThickness: 1.0,   // stroke thickness multiplier (0.4 - 2.5)
      songTitle: 'Afternoon Clouds / 午後のくもり',
      artistName: 'Kumori / くもり',
      handle: '@KumoriMusicWork',
      fontFamily: 'default',
      textBold: false,
      textItalic: false,
      textStroke: false,
      textStrokeColor: '#14171C',
      textSpacing: 0,
      fxGlow: false,
      fxShadow: false,
      fxPower: 18,
      fxGlowColor: '#8DA2B5',
      customLogoImg: null,
      introEnabled: true,
      introDuration: 3.0,
      outroEnabled: true,
      outroDuration: 3.5,
      introOutroBlur: 18,
      introOutroLogoImg: null,
      introOutroArtistText: '',
      ioPreviewMode: 'auto', // 'auto' | 'intro' | 'outro'
      customColors: {
        title: null,      // null = ikut tema (primaryColor)
        artist: null,     // null = ikut tema (accentColor)
        tag: null,        // null = ikut tema (accentColor)
        visualizer: null, // null = ikut tema (primaryColor + accentColor)
        progress: null,   // null = ikut tema (primaryColor)
        logo: null,       // null = ikut tema (primaryColor)
        motif1: null,
        motif2: null,
        motif3: null,
        motif4: null,
      },

      // Interactive Move, Resize & Hide Layout (Normalized 0..1 coordinates + scale)
      selectedEl: null,     // 'logo' | 'title' | 'visualizer' | 'progress' | 'motif1'..'motif4' | null
      activeControlEl: 'visualizer',
      layout: {
        logo:       { x: 0.5,  y: 0.25, scale: 0.95 },
        title:      { x: 0.5,  y: 0.43, scale: 1.0 },
        tag:        { x: 0.5,  y: 0.90, scale: 1.0 },
        visualizer: { x: 0.5,  y: 0.64, scale: 1.0 },
        progress:   { x: 0.5,  y: 0.81, scale: 1.0 },
        motif1:     { x: 0.11, y: 0.20, scale: 1.0 },
        motif2:     { x: 0.10, y: 0.78, scale: 1.0 },
        motif3:     { x: 0.89, y: 0.24, scale: 1.0 },
        motif4:     { x: 0.90, y: 0.80, scale: 1.0 },
      },
      visible: {
        logo: true,
        title: true,
        tag: true,
        visualizer: true,
        progress: true,
        motif1: true,
        motif2: true,
        motif3: true,
        motif4: true,
      },

      // Audio state
      hasAudio: false,
      isPlaying: false,
      loopPreview: false,
      fileName: '',
      audioFileObj: null,   // Original File object for offline decoding
      seekPeaks: null,      // Float32Array normalized peaks for SoundCloud-style seek bar

      // UI Theme, Scale & Preview Zoom state
      uiDark: true,
      uiScale: 1.0,
      lang: 'id',
      previewZoom: 1,
      customStageH: null,

      // Offline Render state
      renderStartSec: 0,
      renderEndSec: null,   // null = otomatis sampai akhir lagu
      isRendering: false,
      renderCancelled: false,
    };

    /* ========================================================================
       2. DOM REFERENCES, LAYOUT HELPERS & WEB AUDIO ENGINE
       ======================================================================== */
    const canvas = document.getElementById('visualizerCanvas');
    const ctx = canvas.getContext('2d');
    const statusText = document.getElementById('statusText');
    const statusDot = document.getElementById('statusDot');
    const playIcon = document.getElementById('playIcon');
    const pauseIcon = document.getElementById('pauseIcon');
    const waveformSeekWrap = document.getElementById('waveformSeekWrap');
    const waveformSeekCanvas = document.getElementById('waveformSeekCanvas');
    const waveformSeekCtx = waveformSeekCanvas.getContext('2d');
    const waveformHoverTip = document.getElementById('waveformHoverTip');
    const currentTimeEl = document.getElementById('currentTimeEl');
    const totalTimeEl = document.getElementById('totalTimeEl');
    const renderOverlay = document.getElementById('renderOverlay');
    const renderProgressBar = document.getElementById('renderProgressBar');
    const renderPctText = document.getElementById('renderPctText');
    const renderDetailText = document.getElementById('renderDetailText');
    const resDimLabel = document.getElementById('resDimLabel');

    const EL_LABELS = {
      logo: 'Logo',
      title: 'Judul & Artis',
      tag: 'Tag',
      visualizer: 'Waveform',
      progress: 'Progress Bar',
      motif1: 'Hiasan 1',
      motif2: 'Hiasan 2',
      motif3: 'Hiasan 3',
      motif4: 'Hiasan 4',
    };

    const MOTIF_CONFIGS = {
      motif1: { dir:  1, baseW: 140, driftMul:  0.9, swayMul: -0.25, useAccent: true,  baseLineW: 2.0 },
      motif2: { dir:  1, baseW: 110, driftMul: -0.6, swayMul:  0.30, useAccent: false, baseLineW: 2.0 },
      motif3: { dir: -1, baseW: 120, driftMul: -0.9, swayMul:  0.25, useAccent: false, baseLineW: 2.0 },
      motif4: { dir: -1, baseW: 145, driftMul:  0.7, swayMul: -0.30, useAccent: true,  baseLineW: 2.0 },
    };

    function getDefaultLayout(ratio, style) {
      const isVert = ratio === '9:16';
      const logoY = isVert ? 0.26 : 0.25;
      const titleY = isVert ? 0.42 : 0.43;
      const visY = style === 'circle' ? logoY : (isVert ? 0.62 : 0.64);
      const progY = isVert ? 0.80 : 0.81;
      const tagY = isVert ? 0.88 : 0.90;
      return {
        logo:       { x: 0.5,  y: logoY,  scale: 0.95 },
        title:      { x: 0.5,  y: titleY, scale: 1.0 },
        tag:        { x: 0.5,  y: tagY,   scale: 1.0 },
        visualizer: { x: 0.5,  y: visY,   scale: 1.0 },
        progress:   { x: 0.5,  y: progY,  scale: 1.0 },
        motif1:     { x: 0.11, y: 0.20,   scale: 1.0 },
        motif2:     { x: 0.10, y: 0.78,   scale: 1.0 },
        motif3:     { x: 0.89, y: 0.24,   scale: 1.0 },
        motif4:     { x: 0.90, y: 0.80,   scale: 1.0 },
      };
    }

    function getDefaultVisible() {
      return {
        logo: true,
        title: true,
        tag: true,
        visualizer: true,
        progress: true,
        motif1: true,
        motif2: true,
        motif3: true,
        motif4: true,
      };
    }

    function applyCanvasResolution() {
      const base = state.resolution || 1080;
      let w = 1920, h = 1080;
      if (state.ratio === '16:9') {
        w = Math.round((base * 16) / 9);
        h = base;
      } else if (state.ratio === '9:16') {
        w = base;
        h = Math.round((base * 16) / 9);
      } else {
        w = base;
        h = base;
      }
      canvas.width = w;
      canvas.height = h;
      if (resDimLabel) resDimLabel.textContent = `${w} × ${h}`;
    }

    // Web Audio API & HTML5 Audio Element
    let audioCtx = null;
    let analyser = null;
    let masterGain = null;
    let mediaSource = null;
    const htmlAudio = new Audio();
    htmlAudio.crossOrigin = 'anonymous';

    function initAudioContext() {
      if (!audioCtx) {
        const AC = window.AudioContext || window.webkitAudioContext;
        audioCtx = new AC();
        analyser = audioCtx.createAnalyser();
        analyser.fftSize = 2048;
        analyser.smoothingTimeConstant = state.smoothing;

        masterGain = audioCtx.createGain();
        const volInput = document.getElementById('volumeSlider');
        masterGain.gain.value = volInput ? parseFloat(volInput.value) : 0.85;

        masterGain.connect(analyser);
        analyser.connect(audioCtx.destination);

        mediaSource = audioCtx.createMediaElementSource(htmlAudio);
        mediaSource.connect(masterGain);
      }
      if (audioCtx.state === 'suspended') {
        audioCtx.resume();
      }
    }

    function loadAudioFile(file) {
      if (!file) return;
      initAudioContext();

      const url = URL.createObjectURL(file);
      htmlAudio.src = url;
      htmlAudio.load();

      state.hasAudio = true;
      state.fileName = file.name;
      state.audioFileObj = file;
      state.seekPeaks = null;
      extractSeekWaveformPeaks(file);
      const cleanName = file.name.replace(/\.[^/.]+$/, '');
      document.getElementById('audioSourceLabel').textContent = file.name;

      // Auto-fill song title if still default
      const titleInput = document.getElementById('songTitleInput');
      if (titleInput.value === 'Afternoon Clouds / 午後のくもり') {
        titleInput.value = cleanName;
        state.songTitle = cleanName;
      }

      htmlAudio.play().then(() => {
        state.isPlaying = true;
        syncPlayIcons();
        updateStatus(`Memutar: ${cleanName}`, '#2B303A');
      }).catch(() => {
        state.isPlaying = false;
        syncPlayIcons();
        updateStatus('File siap — klik tombol Putar atau Render MP4', '#8DA2B5');
      });
    }

    function togglePlayPause() {
      if (!state.hasAudio) {
        updateStatus('Unggah file audio terlebih dahulu', '#8DA2B5');
        document.getElementById('audioInput').click();
        return;
      }
      initAudioContext();
      if (htmlAudio.paused) {
        htmlAudio.play();
        state.isPlaying = true;
        updateStatus(`Memutar: ${state.fileName}`, '#2B303A');
      } else {
        htmlAudio.pause();
        state.isPlaying = false;
        updateStatus('Dijeda', '#8DA2B5');
      }
      syncPlayIcons();
    }

    htmlAudio.addEventListener('ended', () => {
      if (state.loopPreview) {
        htmlAudio.currentTime = 0;
        htmlAudio.play().then(() => {
          state.isPlaying = true;
          syncPlayIcons();
          updateStatus(`Looping: ${state.fileName}`, '#2B303A');
        }).catch(() => {
          state.isPlaying = false;
          syncPlayIcons();
        });
        return;
      }
      state.isPlaying = false;
      syncPlayIcons();
      updateStatus('Lagu selesai', '#8DA2B5');
    });

    /* ========================================================================
       3. OFFLINE DIRECT MP4 RENDERER (WEBCODECS + MP4-MUXER + RADIX-2 FFT)
       ======================================================================== */
    const codecBadge = document.getElementById('codecBadge');
    const supportsWebCodecs = typeof VideoEncoder !== 'undefined' && typeof AudioEncoder !== 'undefined' && typeof Mp4Muxer !== 'undefined';

    if (supportsWebCodecs) {
      codecBadge.textContent = 'WebCodecs MP4';
      codecBadge.style.backgroundColor = '#EFECE5';
    } else {
      codecBadge.textContent = 'Browser Tidak Mendukung';
      codecBadge.title = 'Gunakan Chrome, Edge, atau Safari versi terbaru untuk direct render MP4.';
    }

    // Fast In-Place Radix-2 Cooley-Tukey FFT for Offline Audio Analysis
    function fftRadix2(re, im) {
      const n = re.length;
      for (let i = 1, j = 0; i < n; i++) {
        let bit = n >> 1;
        for (; j & bit; bit >>= 1) j ^= bit;
        j ^= bit;
        if (i < j) {
          let tmp = re[i]; re[i] = re[j]; re[j] = tmp;
          tmp = im[i]; im[i] = im[j]; im[j] = tmp;
        }
      }
      for (let len = 2; len <= n; len <<= 1) {
        const ang = (-2 * Math.PI) / len;
        const wlenRe = Math.cos(ang);
        const wlenIm = Math.sin(ang);
        for (let i = 0; i < n; i += len) {
          let wRe = 1, wIm = 0;
          for (let j = 0; j < len / 2; j++) {
            const uRe = re[i + j], uIm = im[i + j];
            const vRe = re[i + j + len / 2] * wRe - im[i + j + len / 2] * wIm;
            const vIm = re[i + j + len / 2] * wIm + im[i + j + len / 2] * wRe;
            re[i + j] = uRe + vRe;
            im[i + j] = uIm + vIm;
            re[i + j + len / 2] = uRe - vRe;
            im[i + j + len / 2] = uIm - vIm;
            const nextWRe = wRe * wlenRe - wIm * wlenIm;
            wIm = wRe * wlenIm + wIm * wlenRe;
            wRe = nextWRe;
          }
        }
      }
    }

    // Precompute Hann window for FFT size 2048
    const OFFLINE_FFT_SIZE = 2048;
    const HANN_WINDOW = new Float32Array(OFFLINE_FFT_SIZE);
    for (let i = 0; i < OFFLINE_FFT_SIZE; i++) {
      HANN_WINDOW[i] = 0.5 * (1 - Math.cos((2 * Math.PI * i) / (OFFLINE_FFT_SIZE - 1)));
    }

    async function findSupportedH264Config(width, height, fps, bitrate) {
      // Include High/Main/Baseline profiles up to Level 5.2 for 4K 60fps support
      const is4K = Math.max(width, height) > 2048;
      const codecs = is4K
        ? ['avc1.640034', 'avc1.640033', 'avc1.4d0033', 'avc1.420033', 'avc1.640032', 'avc1.64002a']
        : ['avc1.64002a', 'avc1.640033', 'avc1.4d002a', 'avc1.42002a', 'avc1.640028', 'avc1.42001f'];
      for (const codec of codecs) {
        const cfg = {
          codec,
          width,
          height,
          bitrate,
          framerate: fps,
          avc: { format: 'avc' },
        };
        try {
          const res = await VideoEncoder.isConfigSupported(cfg);
          if (res.supported) return cfg;
        } catch (_) {}
      }
      return null;
    }

    async function renderVideoOffline() {
      if (state.isRendering) return;
      if (!supportsWebCodecs) {
        updateStatus('Browser ini belum mendukung WebCodecs MP4 (gunakan Chrome/Edge/Safari terbaru)', '#E06C75');
        return;
      }

      if (!state.hasAudio || !state.audioFileObj) {
        updateStatus('Unggah file audio terlebih dahulu sebelum render MP4', '#E06C75');
        return;
      }

      // Pause live preview while rendering
      if (state.isPlaying) {
        state.isPlaying = false;
        htmlAudio.pause();
        syncPlayIcons();
      }

      state.isRendering = true;
      state.renderCancelled = false;
      renderOverlay.classList.remove('hidden');
      renderProgressBar.style.width = '0%';
      renderPctText.textContent = '0%';
      renderDetailText.textContent = 'Mendekode audio...';
      updateStatus('Memulai direct render MP4...', '#2B303A');

      try {
        initAudioContext();

        // 1. Decode uploaded audio file
        const arrayBuf = await state.audioFileObj.arrayBuffer();
        const audioBuffer = await audioCtx.decodeAudioData(arrayBuf.slice(0));

        if (state.renderCancelled) throw new Error('CANCELLED');

        const w = canvas.width;
        const h = canvas.height;
        const fps = Math.min(60, Math.max(24, state.fps));
        const fullDuration = audioBuffer.duration;
        const clipStart = Math.max(0, Math.min(fullDuration - 0.1, Number(state.renderStartSec) || 0));
        const rawEnd = (state.renderEndSec !== null && !isNaN(state.renderEndSec)) ? Number(state.renderEndSec) : fullDuration;
        const clipEnd = Math.max(clipStart + 0.1, Math.min(fullDuration, rawEnd));
        const duration = clipEnd - clipStart;
        const totalFrames = Math.ceil(duration * fps);
        const sampleRate = audioBuffer.sampleRate;
        const numChannels = Math.min(2, audioBuffer.numberOfChannels);
        const bitrate = state.videoBitrate;

        // 2. Check H.264 Video & AAC Audio Encoder Support
        const videoConfig = await findSupportedH264Config(w, h, fps, bitrate);
        if (!videoConfig) {
          throw new Error('Codec H.264 tidak didukung pada resolusi/FPS ini di browser Anda (coba turunkan ke 1080p atau 30 FPS).');
        }

        const audioConfig = {
          codec: 'mp4a.40.2',
          numberOfChannels: numChannels,
          sampleRate,
          bitrate: state.audioBitrate,
        };
        const audioSupport = await AudioEncoder.isConfigSupported(audioConfig);
        const includeAudio = !!(audioSupport && audioSupport.supported);

        // 3. Setup MP4 Muxer
        const target = new Mp4Muxer.ArrayBufferTarget();
        const muxer = new Mp4Muxer.Muxer({
          target,
          video: { codec: 'avc', width: w, height: h },
          audio: includeAudio ? { codec: 'aac', numberOfChannels: numChannels, sampleRate } : undefined,
          fastStart: 'in-memory',
        });

        const videoEncoder = new VideoEncoder({
          output: (chunk, meta) => muxer.addVideoChunk(chunk, meta),
          error: (e) => { throw e; },
        });
        videoEncoder.configure(videoConfig);

        // 4. Encode Audio Track first (very fast offline)
        if (includeAudio) {
          renderDetailText.textContent = 'Mengenkode trek audio (AAC)...';
          const audioEncoder = new AudioEncoder({
            output: (chunk, meta) => muxer.addAudioChunk(chunk, meta),
            error: (e) => { throw e; },
          });
          audioEncoder.configure(audioConfig);

          const chunkFrames = 4096;
          const startSampleIdx = Math.max(0, Math.floor(clipStart * sampleRate));
          const endSampleIdx = Math.min(audioBuffer.length, Math.ceil(clipEnd * sampleRate));
          const ch0 = audioBuffer.getChannelData(0);
          const ch1 = numChannels > 1 ? audioBuffer.getChannelData(1) : ch0;

          for (let offset = startSampleIdx; offset < endSampleIdx; offset += chunkFrames) {
            if (state.renderCancelled) {
              audioEncoder.close();
              videoEncoder.close();
              throw new Error('CANCELLED');
            }
            const len = Math.min(chunkFrames, endSampleIdx - offset);
            const planar = new Float32Array(len * numChannels);
            planar.set(ch0.subarray(offset, offset + len), 0);
            if (numChannels > 1) {
              planar.set(ch1.subarray(offset, offset + len), len);
            }
            const audioData = new AudioData({
              format: 'f32-planar',
              sampleRate,
              numberOfFrames: len,
              numberOfChannels: numChannels,
              timestamp: Math.round(((offset - startSampleIdx) / sampleRate) * 1_000_000),
              data: planar,
            });
            audioEncoder.encode(audioData);
            audioData.close();
          }
          await audioEncoder.flush();
          audioEncoder.close();
        }

        // 5. Prepare mono mixdown for offline FFT analysis
        const mono = new Float32Array(audioBuffer.length);
        const c0 = audioBuffer.getChannelData(0);
        if (audioBuffer.numberOfChannels > 1) {
          const c1 = audioBuffer.getChannelData(1);
          for (let i = 0; i < mono.length; i++) mono[i] = (c0[i] + c1[i]) * 0.5;
        } else {
          mono.set(c0);
        }

        const re = new Float32Array(OFFLINE_FFT_SIZE);
        const im = new Float32Array(OFFLINE_FFT_SIZE);
        const prevMag = new Float32Array(OFFLINE_FFT_SIZE / 2);
        const freqData = new Uint8Array(OFFLINE_FFT_SIZE / 2);
        const timeData = new Uint8Array(OFFLINE_FFT_SIZE / 2);

        // Reset visual smoothing buffers for clean start
        smoothedBars.fill(0);
        smoothBass = 0;
        let offlineDrift = 0;
        const dt = 1 / fps;
        const minDb = -100;
        const maxDb = -30;
        const dbRange = maxDb - minDb;

        // 6. Offline Frame-by-Frame Render Loop
        for (let frameIdx = 0; frameIdx < totalFrames; frameIdx++) {
          if (state.renderCancelled) {
            videoEncoder.close();
            throw new Error('CANCELLED');
          }

          const timeSec = frameIdx / fps;
          const audioTimeSec = clipStart + timeSec;
          const centerSample = Math.floor(audioTimeSec * sampleRate);
          const startSample = centerSample - (OFFLINE_FFT_SIZE >> 1);

          // Populate time domain & windowed FFT buffer
          for (let i = 0; i < OFFLINE_FFT_SIZE; i++) {
            const sIdx = startSample + i;
            const sVal = (sIdx >= 0 && sIdx < mono.length) ? mono[sIdx] : 0;
            re[i] = sVal * HANN_WINDOW[i];
            im[i] = 0;
            if (i < timeData.length) {
              timeData[i] = Math.max(0, Math.min(255, Math.round((sVal * 0.5 + 0.5) * 255)));
            }
          }

          fftRadix2(re, im);

          // Convert FFT magnitudes to smoothed byte frequency data (0..255)
          const sm = state.smoothing;
          for (let b = 0; b < freqData.length; b++) {
            const mag = Math.sqrt(re[b] * re[b] + im[b] * im[b]) / (OFFLINE_FFT_SIZE * 0.5);
            prevMag[b] = sm * prevMag[b] + (1 - sm) * mag;
            const db = 20 * Math.log10(prevMag[b] + 1e-12);
            const norm = (db - minDb) / dbRange;
            freqData[b] = Math.max(0, Math.min(255, Math.round(norm * 255)));
          }

          offlineDrift += dt;
          const progress = Math.min(1, timeSec / duration);

          // Draw frame onto canvas (isExport = true hides interactive selection guides)
          drawScene(freqData, timeData, progress, offlineDrift, sampleRate, true, timeSec, duration);

          // Encode VideoFrame
          const timestampUs = Math.round(timeSec * 1_000_000);
          const durationUs = Math.round(dt * 1_000_000);
          const vFrame = new VideoFrame(canvas, { timestamp: timestampUs, duration: durationUs });
          videoEncoder.encode(vFrame, { keyFrame: frameIdx % (fps * 2) === 0 });
          vFrame.close();

          // Backpressure & UI yield every few frames
          if (videoEncoder.encodeQueueSize > 8 || frameIdx % 5 === 0) {
            const pct = Math.min(99, Math.round((frameIdx / totalFrames) * 100));
            renderProgressBar.style.width = `${pct}%`;
            renderPctText.textContent = `${pct}%`;
            renderDetailText.textContent = `Frame ${frameIdx + 1} / ${totalFrames} (${fps} FPS • ${w}×${h})`;
            while (videoEncoder.encodeQueueSize > 12 && !state.renderCancelled) {
              await new Promise(r => setTimeout(r, 8));
            }
            await new Promise(r => setTimeout(r, 0));
          }
        }

        // 7. Finalize & Download / Native Save As MP4
        renderDetailText.textContent = 'Menyelesaikan & membungkus file MP4...';
        renderProgressBar.style.width = '99%';
        renderPctText.textContent = '99%';

        await videoEncoder.flush();
        videoEncoder.close();
        muxer.finalize();

        const safeTitle = (state.songTitle || 'kumori_visualizer').replace(/[^a-zA-Z0-9_\-\u3040-\u30ff\u4e00-\u9faf]+/g, '_');
        const resTag = state.resolution === 2160 ? '4K' : `${state.resolution}p`;
        const fileName = `Kumori_${safeTitle}_${resTag}_${fps}fps.mp4`;

        if (window.__TAURI__?.core?.invoke) {
          // Mode Aplikasi Windows (Tauri) -> Dialog Save As Native
          renderDetailText.textContent = 'Memilih lokasi simpan MP4...';
          const mp4Bytes = new Uint8Array(target.buffer);
          const asciiFileName = fileName.replace(/[^\x20-\x7E]/g, '').replace(/_+/g, '_');
          const savedPath = await window.__TAURI__.core.invoke(
            'save_mp4_dialog',
            mp4Bytes,
            { headers: { 'x-file-name': asciiFileName } }
          );

          renderProgressBar.style.width = '100%';
          renderPctText.textContent = '100%';
          if (savedPath) {
            updateStatus(`Tersimpan! File MP4 ${resTag} (${fps} FPS) berhasil disimpan.`, '#2B303A');
          } else {
            updateStatus('Penyimpanan file MP4 dibatalkan.', '#8DA2B5');
          }
        } else {
          // Mode Browser Biasa -> Download standar
          const blob = new Blob([target.buffer], { type: 'video/mp4' });
          const url = URL.createObjectURL(blob);
          const a = document.createElement('a');
          a.href = url;
          a.download = fileName;
          document.body.appendChild(a);
          a.click();
          a.remove();
          setTimeout(() => URL.revokeObjectURL(url), 6000);

          renderProgressBar.style.width = '100%';
          renderPctText.textContent = '100%';
          updateStatus(`Render selesai! File MP4 ${resTag} (${fps} FPS) telah diunduh.`, '#2B303A');
        }
      } catch (err) {
        if (err && err.message === 'CANCELLED') {
          updateStatus('Render MP4 dibatalkan.', '#8DA2B5');
        } else {
          console.error(err);
          updateStatus(`Gagal render MP4: ${err.message || 'Kesalahan encoder'}`, '#E06C75');
        }
      } finally {
        state.isRendering = false;
        renderOverlay.classList.add('hidden');
      }
    }

    /* ========================================================================
       4. CANVAS DRAWING — JAPANESE MINIMALIST AESTHETIC & LOG FREQUENCY MAPPING
       ======================================================================== */
    let smoothedBars = new Float32Array(72);
    let smoothBass = 0;
    let lastFrameTime = performance.now();
    let driftTime = 0;

    // Bounding boxes recorded every frame for interactive hit-testing & resize handles
    const elementBoxes = {
      logo:       { x: 0, y: 0, w: 0, h: 0 },
      title:      { x: 0, y: 0, w: 0, h: 0 },
      tag:        { x: 0, y: 0, w: 0, h: 0 },
      visualizer: { x: 0, y: 0, w: 0, h: 0 },
      progress:   { x: 0, y: 0, w: 0, h: 0 },
      motif1:     { x: 0, y: 0, w: 0, h: 0 },
      motif2:     { x: 0, y: 0, w: 0, h: 0 },
      motif3:     { x: 0, y: 0, w: 0, h: 0 },
      motif4:     { x: 0, y: 0, w: 0, h: 0 },
    };

    const dragState = {
      mode: null,      // 'move' | 'resize' | null
      target: null,    // 'logo' | 'title' | 'visualizer' | 'progress'
      startX: 0,
      startY: 0,
      origX: 0.5,
      origY: 0.5,
      origScale: 1.0,
      snappedX: false,
    };

    const EQ_CENTER_FREQS = [60, 250, 1000, 4000, 12000];
    const EQ_LOG_FREQS = EQ_CENTER_FREQS.map(f => Math.log10(f));

    // Smoothly interpolate 5-Band EQ gain at any frequency (in log-Hz space)
    function getEqGainAtFreq(freqHz) {
      const bands = state.eqBands;
      const lf = Math.log10(Math.max(20, freqHz));
      if (lf <= EQ_LOG_FREQS[0]) return bands[0];
      if (lf >= EQ_LOG_FREQS[4]) return bands[4];
      for (let i = 0; i < 4; i++) {
        if (lf >= EQ_LOG_FREQS[i] && lf <= EQ_LOG_FREQS[i + 1]) {
          const t = (lf - EQ_LOG_FREQS[i]) / (EQ_LOG_FREQS[i + 1] - EQ_LOG_FREQS[i]);
          // Cosine interpolation for smooth graphic EQ curve
          const mu = (1 - Math.cos(t * Math.PI)) * 0.5;
          return bands[i] * (1 - mu) + bands[i + 1] * mu;
        }
      }
      return 1.0;
    }

    // Map bar index i of count logarithmically across [state.minFreq, state.maxFreq] + apply 5-Band EQ
    function sampleFrequencyRange(freqData, barIdx, totalBars, customSampleRate) {
      if (!freqData || !freqData.length) return 0;
      const sampleRate = customSampleRate || (audioCtx ? audioCtx.sampleRate : 44100);
      const nyquist = sampleRate / 2;
      const binCount = freqData.length;

      const minF = Math.max(20, state.minFreq);
      const maxF = Math.min(nyquist, Math.max(minF + 50, state.maxFreq));

      const t0 = barIdx / totalBars;
      const t1 = (barIdx + 1) / totalBars;

      // Logarithmic frequency boundaries for balanced low-to-high visual distribution
      const fStart = minF * Math.pow(maxF / minF, t0);
      const fEnd   = minF * Math.pow(maxF / minF, t1);
      const fCenter = Math.sqrt(fStart * fEnd);

      const binStart = Math.max(0, Math.floor((fStart / nyquist) * binCount));
      const binEnd   = Math.min(binCount - 1, Math.max(binStart, Math.floor((fEnd / nyquist) * binCount)));

      let sum = 0;
      let n = 0;
      for (let b = binStart; b <= binEnd; b++) {
        sum += freqData[b];
        n++;
      }
      const baseVal = n > 0 ? (sum / (n * 255)) : 0;
      return baseVal * getEqGainAtFreq(fCenter);
    }

    // Draw flat 2D minimalist cloud & eighth musical note emblem (64x48 viewBox)
    function drawVectorCloudLogo(cx, cy, scale, primaryColor, accentColor) {
      ctx.save();
      ctx.translate(cx, cy);
      ctx.scale(scale, scale);
      ctx.translate(-32, -24);

      ctx.lineCap = 'round';
      ctx.lineJoin = 'round';

      // Cloud silhouette outline
      const cloudPath = new Path2D('M18 38H44C50.6274 38 56 32.6274 56 26C56 20.1 51.7 15.2 46 14.2C44.2 8.9 39.2 5 33.2 5C25.9 5 20 10.9 20 18.2C20 18.7 20 19.2 20.1 19.7C14.4 20.4 10 25.2 10 31C10 34.9 13.6 38 18 38Z');
      ctx.strokeStyle = primaryColor;
      ctx.lineWidth = 3.2;
      ctx.stroke(cloudPath);

      // Eighth musical note stem & flag
      const noteStemPath = new Path2D('M36 30V11L46 15');
      ctx.strokeStyle = primaryColor;
      ctx.lineWidth = 3.2;
      ctx.stroke(noteStemPath);

      // Musical note head
      ctx.beginPath();
      ctx.arc(32.5, 30, 4, 0, Math.PI * 2);
      ctx.fillStyle = primaryColor;
      ctx.fill();

      // Subtle muted blue-grey curved accent
      const accentCurvePath = new Path2D('M24 38H34C38 38 41 35.5 42.5 32.5');
      ctx.strokeStyle = accentColor;
      ctx.lineWidth = 3.2;
      ctx.stroke(accentCurvePath);

      ctx.restore();
    }

    function drawJapaneseCloudMotifs(w, h, accentColor, mistColor, bassBoost, resScale) {
      ctx.save();
      ctx.lineCap = 'round';
      const drift = Math.sin(driftTime * 0.4) * 14 * resScale;
      const sway = bassBoost * 10 * resScale;
      const ratioMul = state.ratio === '9:16' ? 0.72 : 1;

      Object.keys(MOTIF_CONFIGS).forEach((key) => {
        if (!state.visible[key]) {
          elementBoxes[key] = { x: 0, y: 0, w: 0, h: 0 };
          return;
        }
        const cfg = MOTIF_CONFIGS[key];
        const pos = state.layout[key];
        const mScale = pos.scale * resScale;
        const width = cfg.baseW * ratioMul * mScale;
        const gapY = 12 * mScale;
        const cx = pos.x * w + drift * cfg.driftMul;
        const cy = pos.y * h + sway * cfg.swayMul;

        const col = state.customColors[key] || (cfg.useAccent ? accentColor : mistColor);
        const lw = Math.max(1.5, cfg.baseLineW * mScale);

        const xStart = cx - (width * 0.5) * cfg.dir;
        const xEnd   = cx + (width * 0.5) * cfg.dir;

        // Main kasumi horizontal stroke
        ctx.save();
        ctx.globalAlpha = state.customColors[key] ? 0.9 : (cfg.useAccent ? 0.55 : 0.85);
        ctx.strokeStyle = col;
        ctx.fillStyle = col;
        ctx.lineWidth = lw;

        ctx.beginPath();
        ctx.moveTo(xStart, cy - gapY * 0.5);
        ctx.lineTo(xEnd - cfg.dir * (16 * mScale), cy - gapY * 0.5);
        ctx.stroke();

        // Small minimalist dot accent at the tip
        ctx.beginPath();
        ctx.arc(xEnd - cfg.dir * (4 * mScale), cy - gapY * 0.5, 2.4 * mScale, 0, Math.PI * 2);
        ctx.fill();

        // Secondary offset mist line below
        ctx.globalAlpha *= 0.6;
        ctx.beginPath();
        ctx.moveTo(xStart + cfg.dir * (width * 0.24), cy + gapY * 0.5);
        ctx.lineTo(xEnd, cy + gapY * 0.5);
        ctx.stroke();
        ctx.restore();

        const boxH = Math.max(gapY + 14 * mScale, 28 * resScale);
        elementBoxes[key] = {
          x: cx - width / 2,
          y: cy - boxH / 2,
          w: width,
          h: boxH,
        };
      });

      ctx.restore();
    }

    // Subtle Japanese editorial hairline frame & corner ticks
    function drawEditorialFrame(w, h, mistColor, accentColor, resScale) {
      const inset = Math.round(42 * resScale);
      const tick = Math.round(14 * resScale);
      ctx.save();
      ctx.strokeStyle = mistColor;
      ctx.lineWidth = Math.max(1, 1.4 * resScale);
      ctx.globalAlpha = state.darkCanvas ? 0.5 : 0.85;
      ctx.strokeRect(inset, inset, w - inset * 2, h - inset * 2);

      // Crisp corner registration marks
      ctx.strokeStyle = accentColor;
      ctx.globalAlpha = 0.55;
      ctx.lineWidth = Math.max(1.5, 2 * resScale);
      const corners = [
        [inset, inset, 1, 1],
        [w - inset, inset, -1, 1],
        [inset, h - inset, 1, -1],
        [w - inset, h - inset, -1, -1],
      ];
      for (const [cx, cy, dx, dy] of corners) {
        ctx.beginPath();
        ctx.moveTo(cx, cy + dy * tick);
        ctx.lineTo(cx, cy);
        ctx.lineTo(cx + dx * tick, cy);
        ctx.stroke();
      }
      ctx.restore();
    }

    // Draw background (solid color OR cover-scaled custom image with blur & dim overlay)
    function drawBackground(w, h) {
      ctx.fillStyle = state.bgColor;
      ctx.fillRect(0, 0, w, h);

      if (state.bgImage) {
        ctx.save();
        const img = state.bgImage;
        const imgRatio = img.width / img.height;
        const canvasRatio = w / h;
        let drawW, drawH, offsetX, offsetY;

        if (imgRatio > canvasRatio) {
          drawH = h;
          drawW = h * imgRatio;
          offsetX = (w - drawW) / 2;
          offsetY = 0;
        } else {
          drawW = w;
          drawH = w / imgRatio;
          offsetX = 0;
          offsetY = (h - drawH) / 2;
        }

        // Expand slightly when blurred so edges stay clean without dark halos
        const pad = state.bgBlur > 0 ? state.bgBlur * 2 : 0;
        if (state.bgBlur > 0) {
          ctx.filter = `blur(${state.bgBlur}px)`;
        }
        ctx.drawImage(img, offsetX - pad, offsetY - pad, drawW + pad * 2, drawH + pad * 2);
        ctx.restore();

        // Optional dim/tint overlay for legibility
        if (state.bgDim > 0) {
          ctx.save();
          ctx.fillStyle = state.darkCanvas
            ? `rgba(20, 23, 28, ${state.bgDim / 100})`
            : `rgba(247, 246, 242, ${state.bgDim / 100})`;
          ctx.fillRect(0, 0, w, h);
          ctx.restore();
        }
      }
    }

    // Shared pure scene renderer for both Live Preview and Offline MP4 Export
        /* ========================================================================
       4b. INTRO & OUTRO OVERLAY (BLURRED MAIN VIDEO + FLOATING LOGO & ARTIST)
       ======================================================================== */
    const ioBlurCanvas = document.createElement('canvas');
    const ioBlurCtx = ioBlurCanvas.getContext('2d');

    function easeInOutCubic(t) {
      return t < 0.5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2;
    }

    function computeIntroOutroAlpha(timeSec, durationSec, isExport) {
      // Live manual preview override (never used during MP4 export)
      if (!isExport && state.ioPreviewMode === 'intro') {
        return { alpha: 1, dimAlpha: 1, mode: 'intro' };
      }
      if (!isExport && state.ioPreviewMode === 'outro') {
        return { alpha: 1, dimAlpha: 1, mode: 'outro' };
      }

      if (typeof timeSec !== 'number') return { alpha: 0, dimAlpha: 0, mode: null };

      // Intro envelope at song start (smooth dim + blur fade in & fade out)
      if (state.introEnabled && state.introDuration > 0 && timeSec < state.introDuration) {
        const d = state.introDuration;
        const fadeInEnd = Math.min(0.65, d * 0.28);
        const fadeOutStart = Math.max(fadeInEnd, d - Math.min(1.1, d * 0.38));
        let alpha = 1;
        if (timeSec < fadeInEnd) {
          alpha = easeInOutCubic(Math.max(0, timeSec / fadeInEnd));
        } else if (timeSec > fadeOutStart) {
          alpha = 1 - easeInOutCubic(Math.min(1, (timeSec - fadeOutStart) / Math.max(0.01, d - fadeOutStart)));
        }
        return { alpha, dimAlpha: alpha, mode: 'intro' };
      }

      // Outro envelope at song end (smooth dim + blur fade in & fade out)
      if (state.outroEnabled && state.outroDuration > 0 && durationSec > 0 && timeSec > durationSec - state.outroDuration) {
        const d = state.outroDuration;
        const localT = timeSec - (durationSec - d);
        const fadeInEnd = Math.min(1.1, d * 0.38);
        const fadeOutStart = Math.max(fadeInEnd, d - Math.min(0.85, d * 0.28));
        let alpha = 1;
        if (localT < fadeInEnd) {
          alpha = easeInOutCubic(Math.max(0, localT / fadeInEnd));
        } else if (localT > fadeOutStart) {
          alpha = 1 - easeInOutCubic(Math.min(1, (localT - fadeOutStart) / Math.max(0.01, d - fadeOutStart)));
        }
        return { alpha, dimAlpha: alpha, mode: 'outro' };
      }

      return { alpha: 0, dimAlpha: 0, mode: null };
    }

    function drawIntroOutroOverlay(w, h, resScale, currentDrift, alpha, mode, dimAlpha = alpha) {
      if (alpha <= 0.005) return;

      // Capture current main frame onto offscreen canvas for clean blurred backdrop
      if (ioBlurCanvas.width !== w || ioBlurCanvas.height !== h) {
        ioBlurCanvas.width = w;
        ioBlurCanvas.height = h;
      }
      ioBlurCtx.clearRect(0, 0, w, h);
      ioBlurCtx.drawImage(canvas, 0, 0);

      const blurPx = Math.max(2, state.introOutroBlur * resScale * alpha);
      const pad = blurPx * 2;

      ctx.save();
      // 1. Draw blurred main video frame with smooth fade-in / fade-out
      ctx.globalAlpha = alpha;
      ctx.filter = `blur(${blurPx.toFixed(1)}px)`;
      ctx.drawImage(ioBlurCanvas, -pad, -pad, w + pad * 2, h + pad * 2);
      ctx.filter = 'none';

      // 2. Smooth dim overlay (explicit fade-in & fade-out, no double alpha multiplication)
      ctx.globalAlpha = 1;
      const baseDim = state.darkCanvas ? 0.56 : 0.58;
      ctx.fillStyle = state.darkCanvas
        ? `rgba(10, 12, 16, ${(baseDim * dimAlpha).toFixed(3)})`
        : `rgba(247, 246, 242, ${(baseDim * dimAlpha).toFixed(3)})`;
      ctx.fillRect(0, 0, w, h);

      // 3. Logo & artist text follow smooth alpha
      ctx.globalAlpha = alpha;

      // Floating motion (gentle bob + subtle tilt + breathing scale)
      const floatY = Math.sin(currentDrift * 2.1) * 14 * resScale;
      const swayAngle = Math.sin(currentDrift * 1.25) * 0.025;
      const breath = 1 + Math.sin(currentDrift * 1.7) * 0.025;
      const popScale = (0.90 + 0.10 * alpha) * breath;

      const primaryColor = state.customColors.logo || (state.darkCanvas ? '#F7F6F2' : '#242933');
      const accentColor = state.darkCanvas ? '#B0C4D8' : '#7F95AA';
      const artistColor = state.customColors.artist || (state.darkCanvas ? '#E8ECF2' : '#242933');

      const centerX = w * 0.5;
      const logoY = h * 0.44 + floatY;
      const logoImg = state.introOutroLogoImg || state.customLogoImg;

      ctx.save();
      ctx.translate(centerX, logoY);
      ctx.rotate(swayAngle);
      ctx.scale(popScale, popScale);
      // Soft atmospheric shadow under floating logo
      ctx.shadowColor = state.darkCanvas ? 'rgba(0,0,0,0.45)' : 'rgba(43,48,58,0.16)';
      ctx.shadowBlur = 24 * resScale;
      ctx.shadowOffsetY = 10 * resScale;

      if (logoImg) {
        const target = Math.min(w, h) * 0.24;
        const aspect = logoImg.width / Math.max(1, logoImg.height);
        const lw = aspect >= 1 ? target : target * aspect;
        const lh = aspect >= 1 ? target / aspect : target;
        ctx.drawImage(logoImg, -lw / 2, -lh / 2, lw, lh);
      } else {
        const vScale = resScale * 3.8;
        drawVectorCloudLogo(0, 0, vScale, primaryColor, accentColor);
      }
      ctx.restore();

      // Subtle hairline divider + artist name text floating slightly in sync
      const textY = h * 0.61 + floatY * 0.45;
      const artistText = (state.introOutroArtistText || '').trim() || state.artistName || 'Kumori / くもり';

      ctx.save();
      ctx.strokeStyle = accentColor;
      ctx.globalAlpha = alpha * 0.6;
      ctx.lineWidth = Math.max(1.5, 2 * resScale);
      ctx.lineCap = 'round';
      const ruleW = 46 * resScale * (0.7 + 0.3 * alpha);
      ctx.beginPath();
      ctx.moveTo(centerX - ruleW / 2, textY - 34 * resScale);
      ctx.lineTo(centerX + ruleW / 2, textY - 34 * resScale);
      ctx.stroke();
      ctx.restore();

      const fontSize = Math.round(Math.min(w, h) * 0.042);
      ctx.save();
      ctx.textAlign = 'center';
      ctx.textBaseline = 'middle';
      ctx.font = buildCanvasFont(600, fontSize, state.fontFamily, state.textBold, state.textItalic);
      ctx.fillStyle = artistColor;
      withAssetFX(ctx, state, resScale, () => {
        drawStyledCanvasText(ctx, artistText, centerX, textY, fontSize, state, resScale);
      });
      ctx.restore();

      ctx.restore();
    }

    function drawScene(freqData, timeData, progress, currentDrift, sampleRate, isExport = false, timeSec = null, durationSec = 0) {
      const primaryColor = state.darkCanvas ? '#F7F6F2' : '#242933';
      const accentColor  = state.darkCanvas ? '#B0C4D8' : '#7F95AA';
      const mistColor    = state.darkCanvas ? 'rgba(247, 246, 242, 0.20)' : '#DDE3E8';

      const w = canvas.width;
      const h = canvas.height;
      const minDim = Math.min(w, h);
      const resScale = minDim / 1080; // Resolution-independent visual sizing (720p, 1080p, 4K)

      // 1. Background (Solid or Custom Image) + Subtle Editorial Frame
      drawBackground(w, h);
      if (state.showFrame) drawEditorialFrame(w, h, mistColor, accentColor, resScale);

      // 2. Visual interpolation factor driven by Smoothing slider
      const lerpFactor = Math.max(0.04, 1 - state.smoothing * 0.92);

      // Compute smooth low-frequency energy for gentle motif response
      const targetBass = sampleFrequencyRange(freqData, 0, 10, sampleRate) * state.sensitivity;
      smoothBass += (targetBass - smoothBass) * lerpFactor;

      // Temporarily bind driftTime for motif helper
      const prevDrift = driftTime;
      driftTime = currentDrift;

      // 3. Subtle Japanese cloud-line motifs near edges
      withAssetFX(ctx, state, resScale, () => drawJapaneseCloudMotifs(w, h, accentColor, mistColor, smoothBass, resScale));

      // 4. Layout positions from movable/resizable state
      const isVertical = state.ratio === '9:16';
      const logoPos  = state.layout.logo;
      const titlePos = state.layout.title;
      const tagPos   = state.layout.tag;
      const visPos   = state.layout.visualizer;
      const progPos  = state.layout.progress;

      const logoCX  = logoPos.x * w;
      const logoCY  = logoPos.y * h;
      const titleCX = titlePos.x * w;
      const titleCY = titlePos.y * h;
      const tagCX   = tagPos.x * w;
      const tagCY   = tagPos.y * h;
      const visCX   = visPos.x * w;
      const visCY   = visPos.y * h;
      const progCX  = progPos.x * w;
      const progCY  = progPos.y * h;

      // 5. Visualizer Layer (Resizable + Configurable Waveform Width & Thickness)
      const vScale = visPos.scale;
      const thickMul = state.waveThickness;
      const visPrimary = state.customColors.visualizer || primaryColor;
      const visAccent = state.customColors.visualizer || accentColor;

      if (!state.visible.visualizer) {
        elementBoxes.visualizer = { x: 0, y: 0, w: 0, h: 0 };
      } else if (state.style === 'circle') {
        const baseRadius = minDim * (isVertical ? 0.16 : 0.18) * vScale;
        const maxBarLen = minDim * 0.11 * vScale;
        const barsCount = 64;
        withAssetFX(ctx, state, resScale, () => {
        ctx.save();
        ctx.translate(visCX, visCY);

        ctx.beginPath();
        ctx.arc(0, 0, Math.max(8, baseRadius - 8 * resScale), 0, Math.PI * 2);
        ctx.strokeStyle = mistColor;
        ctx.lineWidth = Math.max(1.5, 2 * resScale * thickMul);
        ctx.stroke();

        for (let i = 0; i < barsCount; i++) {
          const mirrorIdx = i < barsCount / 2 ? i : (barsCount - 1 - i);
          const raw = sampleFrequencyRange(freqData, mirrorIdx, barsCount / 2, sampleRate) * state.sensitivity;
          smoothedBars[i] += (raw - smoothedBars[i]) * lerpFactor;

          const angle = (i / barsCount) * Math.PI * 2 - Math.PI / 2;
          const barLen = 6 * resScale + Math.min(1.4, smoothedBars[i]) * maxBarLen;
          const x1 = Math.cos(angle) * baseRadius;
          const y1 = Math.sin(angle) * baseRadius;
          const x2 = Math.cos(angle) * (baseRadius + barLen);
          const y2 = Math.sin(angle) * (baseRadius + barLen);

          ctx.beginPath();
          ctx.moveTo(x1, y1);
          ctx.lineTo(x2, y2);
          ctx.strokeStyle = i % 2 === 0 ? visPrimary : visAccent;
          ctx.lineWidth = Math.max(2, 3.5 * resScale * thickMul);
          ctx.lineCap = 'round';
          ctx.stroke();
        }
        ctx.restore();
        });

        const boxR = baseRadius + maxBarLen * 0.65;
        elementBoxes.visualizer = { x: visCX - boxR, y: visCY - boxR, w: boxR * 2, h: boxR * 2 };
      } else if (state.style === 'bars') {
        const halfBars = 34;
        const totalVisW = w * (state.waveWidth / 100) * vScale;
        const step = totalVisW / (halfBars * 2);
        const barW = Math.max(2, step * 0.32 * thickMul);
        const maxBarH = minDim * 0.145 * vScale;

        withAssetFX(ctx, state, resScale, () => {
        ctx.save();
        // Subtle center baseline so quiet passages remain crisp & intentional
        ctx.beginPath();
        ctx.moveTo(visCX - totalVisW / 2, visCY);
        ctx.lineTo(visCX + totalVisW / 2, visCY);
        ctx.strokeStyle = mistColor;
        ctx.lineWidth = Math.max(1, 1.5 * resScale);
        ctx.stroke();

        ctx.lineCap = 'round';
        for (let i = 0; i < halfBars; i++) {
          const raw = sampleFrequencyRange(freqData, i, halfBars, sampleRate) * state.sensitivity;
          smoothedBars[i] += (raw - smoothedBars[i]) * lerpFactor;

          const barH = 5 * resScale + Math.min(1.5, smoothedBars[i]) * maxBarH;
          const offset = (i + 0.5) * step;
          const color = i % 3 === 0 ? visAccent : visPrimary;

          ctx.strokeStyle = color;
          ctx.lineWidth = barW;

          ctx.beginPath();
          ctx.moveTo(visCX + offset, visCY - barH / 2);
          ctx.lineTo(visCX + offset, visCY + barH / 2);
          ctx.stroke();

          ctx.beginPath();
          ctx.moveTo(visCX - offset, visCY - barH / 2);
          ctx.lineTo(visCX - offset, visCY + barH / 2);
          ctx.stroke();
        }
        ctx.restore();
        });

        const boxH = Math.max(64 * resScale, maxBarH * 1.15);
        elementBoxes.visualizer = { x: visCX - totalVisW / 2, y: visCY - boxH / 2, w: totalVisW, h: boxH };
      } else if (state.style === 'wave') {
        const waveW = w * (state.waveWidth / 100) * vScale;
        const startX = visCX - waveW / 2;
        const eqAvg = (state.eqBands[0] + state.eqBands[1] + state.eqBands[2] + state.eqBands[3] + state.eqBands[4]) / 5;
        const amp = minDim * 0.08 * state.sensitivity * eqAvg * vScale;

        const drawWaveLayer = (color, lineW, phaseShift, scaleAmp) => {
          ctx.beginPath();
          ctx.strokeStyle = color;
          ctx.lineWidth = Math.max(1.5, lineW * resScale * thickMul);
          ctx.lineCap = 'round';
          ctx.lineJoin = 'round';

          const points = 96;
          for (let i = 0; i <= points; i++) {
            const t = i / points;
            const x = startX + t * waveW;
            const env = Math.sin(t * Math.PI);
            const sampleIdx = Math.floor(t * (timeData.length - 1));
            const v = ((timeData[sampleIdx] - 128) / 128) * amp * scaleAmp;
            const gentleIdle = Math.sin(t * Math.PI * 4 + currentDrift * 1.8 + phaseShift) * 4 * resScale * vScale;
            const y = visCY + (v + gentleIdle) * env;

            if (i === 0) ctx.moveTo(x, y);
            else ctx.lineTo(x, y);
          }
          ctx.stroke();
        };

        withAssetFX(ctx, state, resScale, () => {
          drawWaveLayer(visAccent, 2.6, 1.4, 0.72);
          drawWaveLayer(visPrimary, 3.4, 0, 1.0);
        });

        const boxH = Math.max(70 * resScale, amp * 1.7);
        elementBoxes.visualizer = { x: visCX - waveW / 2, y: visCY - boxH / 2, w: waveW, h: boxH };
      }

      driftTime = prevDrift;

      // 6. Central Emblem (Custom PNG or Flat 2D Vector Cloud-Note)
      if (!state.visible.logo) {
        elementBoxes.logo = { x: 0, y: 0, w: 0, h: 0 };
      } else {
        const logoScale = resScale * (state.style === 'circle' ? 2.1 : 2.6) * logoPos.scale;
        let logoBoxW = 64 * logoScale;
        let logoBoxH = 48 * logoScale;
        if (state.customLogoImg) {
          const targetSize = 64 * logoScale;
          const aspect = state.customLogoImg.width / state.customLogoImg.height;
          logoBoxW = aspect >= 1 ? targetSize : targetSize * aspect;
          logoBoxH = aspect >= 1 ? targetSize / aspect : targetSize;
          withAssetFX(ctx, state, resScale, () => {
            ctx.drawImage(state.customLogoImg, logoCX - logoBoxW / 2, logoCY - logoBoxH / 2, logoBoxW, logoBoxH);
          });
        } else {
          const logoPrimary = state.customColors.logo || primaryColor;
          withAssetFX(ctx, state, resScale, () => {
            drawVectorCloudLogo(logoCX, logoCY, logoScale, logoPrimary, accentColor);
          });
        }
        elementBoxes.logo = { x: logoCX - logoBoxW / 2, y: logoCY - logoBoxH / 2, w: logoBoxW, h: logoBoxH };
      }

      // 7. Typography: Song Title, Minimal Divider & Artist
      if (!state.visible.title) {
        elementBoxes.title = { x: 0, y: 0, w: 0, h: 0 };
      } else {
        ctx.save();
        ctx.textAlign = 'center';
        ctx.textBaseline = 'middle';

        const titleFontSize = Math.round(minDim * (isVertical ? 0.046 : 0.044) * titlePos.scale);
        const artistFontSize = Math.round(minDim * 0.022 * titlePos.scale);
        const artistOffsetY = (isVertical ? 60 : 54) * resScale * titlePos.scale;

        ctx.font = buildCanvasFont(600, titleFontSize, state.fontFamily, state.textBold, state.textItalic);
        ctx.fillStyle = state.customColors.title || primaryColor;
        const titleText = state.songTitle || 'Untitled';
        if ('letterSpacing' in ctx) ctx.letterSpacing = `${((state.textSpacing || 0) * resScale).toFixed(1)}px`;
        const titleW = ctx.measureText(titleText).width;
        withAssetFX(ctx, state, resScale, () => {
          drawStyledCanvasText(ctx, titleText, titleCX, titleCY - artistOffsetY * 0.42, titleFontSize, state, resScale);
        });

        // Minimalist editorial hairline rule between Title and Artist
        const divW = 34 * resScale * titlePos.scale;
        const divY = titleCY + artistOffsetY * 0.14;
        ctx.save();
        ctx.strokeStyle = state.customColors.artist || accentColor;
        ctx.globalAlpha = 0.55;
        ctx.lineWidth = Math.max(1.2, 1.8 * resScale * titlePos.scale);
        ctx.lineCap = 'round';
        ctx.beginPath();
        ctx.moveTo(titleCX - divW / 2, divY);
        ctx.lineTo(titleCX + divW / 2, divY);
        ctx.stroke();
        ctx.restore();

        ctx.font = buildCanvasFont(400, artistFontSize, state.fontFamily, state.textBold, state.textItalic);
        ctx.fillStyle = state.customColors.artist || accentColor;
        const artistText = state.artistName || 'Kumori / くもり';
        if ('letterSpacing' in ctx) ctx.letterSpacing = `${((state.textSpacing || 0) * resScale).toFixed(1)}px`;
        const artistW = ctx.measureText(artistText).width;
        withAssetFX(ctx, state, resScale, () => {
          drawStyledCanvasText(ctx, artistText, titleCX, titleCY + artistOffsetY * 0.68, artistFontSize, state, resScale);
        });
        ctx.restore();

        const tBoxW = Math.max(titleW, artistW, 160 * resScale) + 32 * resScale;
        const tBoxH = titleFontSize + artistOffsetY + artistFontSize * 0.8;
        elementBoxes.title = { x: titleCX - tBoxW / 2, y: titleCY - tBoxH / 2, w: tBoxW, h: tBoxH };
      }

      // 8. Minimal Thin Progress Line + Playhead Dot (Standalone Bar)
      if (!state.visible.progress) {
        elementBoxes.progress = { x: 0, y: 0, w: 0, h: 0 };
      } else {
        const progW = w * (isVertical ? 0.66 : 0.48) * progPos.scale;
        const lineW = Math.max(2, 2.6 * resScale * Math.min(1.8, progPos.scale));
        const progColor = state.customColors.progress || primaryColor;
        const startX = progCX - progW / 2;
        const tipX = startX + progW * Math.min(1, Math.max(0, progress));

        const dotR = Math.max(3, 4.5 * resScale * Math.min(1.6, progPos.scale));
        withAssetFX(ctx, state, resScale, () => {
          ctx.beginPath();
          ctx.moveTo(startX, progCY);
          ctx.lineTo(progCX + progW / 2, progCY);
          ctx.strokeStyle = mistColor;
          ctx.lineWidth = lineW;
          ctx.lineCap = 'round';
          ctx.stroke();

          if (progress > 0) {
            ctx.beginPath();
            ctx.moveTo(startX, progCY);
            ctx.lineTo(tipX, progCY);
            ctx.strokeStyle = progColor;
            ctx.lineWidth = lineW;
            ctx.stroke();
          }

          ctx.beginPath();
          ctx.arc(tipX, progCY, dotR, 0, Math.PI * 2);
          ctx.fillStyle = progColor;
          ctx.fill();
        });

        const pBoxH = Math.max(24 * resScale, dotR * 2 + 16 * resScale);
        elementBoxes.progress = { x: startX, y: progCY - pBoxH / 2, w: progW, h: pBoxH };
      }

      // 8b. Tag / Handle Text (Standalone Movable & Resizable Label Imprint)
      if (!state.visible.tag || !(state.handle || '').trim()) {
        elementBoxes.tag = { x: 0, y: 0, w: 0, h: 0 };
      } else {
        ctx.save();
        ctx.textAlign = 'center';
        ctx.textBaseline = 'middle';
        const tagFontSize = Math.round(minDim * 0.0185 * tagPos.scale);
        ctx.font = buildCanvasFont(500, tagFontSize, state.fontFamily, state.textBold, state.textItalic);
        if ('letterSpacing' in ctx) ctx.letterSpacing = `${(((state.textSpacing || 0) + 2) * resScale).toFixed(1)}px`;
        ctx.fillStyle = state.customColors.tag || accentColor;
        const tagText = state.handle;
        const tagW = ctx.measureText(tagText).width;
        withAssetFX(ctx, state, resScale, () => {
          drawStyledCanvasText(ctx, tagText, tagCX, tagCY, tagFontSize, state, resScale, 2);
        });
        ctx.restore();

        const tagBoxW = Math.max(tagW, 90 * resScale) + 28 * resScale;
        const tagBoxH = tagFontSize + 18 * resScale;
        elementBoxes.tag = { x: tagCX - tagBoxW / 2, y: tagCY - tagBoxH / 2, w: tagBoxW, h: tagBoxH };
      }

      // 8c. Intro & Outro Overlay (Blurred Main Video + Floating Logo & Artist)
      const ioEnv = computeIntroOutroAlpha(timeSec, durationSec, isExport);
      if (ioEnv.alpha > 0.005) {
        drawIntroOutroOverlay(w, h, resScale, currentDrift, ioEnv.alpha, ioEnv.mode, ioEnv.dimAlpha);
      }

      // 9. Interactive Selection Box, Resize Handle & Center Snap Guide (Preview Only)
      if (!isExport && state.selectedEl && state.visible[state.selectedEl] && elementBoxes[state.selectedEl] && elementBoxes[state.selectedEl].w > 0) {
        const b = elementBoxes[state.selectedEl];
        const pad = 12 * resScale;
        const bx = b.x - pad;
        const by = b.y - pad;
        const bw = b.w + pad * 2;
        const bh = b.h + pad * 2;

        ctx.save();
        // Vertical center snap guideline
        if (dragState.snappedX) {
          ctx.beginPath();
          ctx.setLineDash([8 * resScale, 6 * resScale]);
          ctx.strokeStyle = '#8DA2B5';
          ctx.lineWidth = 2 * resScale;
          ctx.moveTo(w / 2, 0);
          ctx.lineTo(w / 2, h);
          ctx.stroke();
        }

        // Dashed selection border
        ctx.setLineDash([8 * resScale, 6 * resScale]);
        ctx.strokeStyle = state.darkCanvas ? 'rgba(247,246,242,0.85)' : 'rgba(43,48,58,0.75)';
        ctx.lineWidth = 2 * resScale;
        ctx.strokeRect(bx, by, bw, bh);
        ctx.setLineDash([]);

        // Label badge on top-left
        const badgeFont = Math.round(13 * resScale);
        ctx.font = `600 ${badgeFont}px "Inter", sans-serif`;
        const lbl = EL_LABELS[state.selectedEl] || state.selectedEl;
        const lblW = ctx.measureText(lbl).width + 16 * resScale;
        const lblH = 22 * resScale;
        ctx.fillStyle = state.darkCanvas ? '#F7F6F2' : '#2B303A';
        ctx.beginPath();
        ctx.roundRect(bx, by - lblH - 4 * resScale, lblW, lblH, 6 * resScale);
        ctx.fill();
        ctx.fillStyle = state.darkCanvas ? '#2B303A' : '#F7F6F2';
        ctx.textAlign = 'left';
        ctx.textBaseline = 'middle';
        ctx.fillText(lbl, bx + 8 * resScale, by - lblH / 2 - 4 * resScale);

        // Bottom-right circular resize handle
        const hr = 9 * resScale;
        ctx.beginPath();
        ctx.arc(bx + bw, by + bh, hr, 0, Math.PI * 2);
        ctx.fillStyle = '#F7F6F2';
        ctx.fill();
        ctx.lineWidth = 2.5 * resScale;
        ctx.strokeStyle = '#2B303A';
        ctx.stroke();
        ctx.restore();
      }
    }

    function renderFrame(now) {
      const dt = Math.min(0.05, (now - lastFrameTime) / 1000);
      lastFrameTime = now;

      // Skip live preview drawing while offline render owns the canvas
      if (!state.isRendering) {
        driftTime += dt;

        updatePlaybackUI();

        const binLen = analyser ? analyser.frequencyBinCount : 1024;
        let freqData = new Uint8Array(binLen);
        let timeData = new Uint8Array(binLen);
        if (analyser && state.isPlaying) {
          analyser.getByteFrequencyData(freqData);
          analyser.getByteTimeDomainData(timeData);
        } else {
          timeData.fill(128);
        }

        let progress = 0;
        if (state.hasAudio && htmlAudio.duration > 0) {
          progress = htmlAudio.currentTime / htmlAudio.duration;
        }

        drawScene(freqData, timeData, progress, driftTime, audioCtx ? audioCtx.sampleRate : 44100, false, state.hasAudio ? htmlAudio.currentTime : null, state.hasAudio && htmlAudio.duration ? htmlAudio.duration : 0);
      }

      requestAnimationFrame(renderFrame);
    }

    /* ========================================================================
       5. UI HELPERS & EVENT LISTENERS
       ======================================================================== */
    function formatTime(sec) {
      if (!sec || isNaN(sec)) return '00:00';
      const m = Math.floor(sec / 60);
      const s = Math.floor(sec % 60);
      return `${m < 10 ? '0' : ''}${m}:${s < 10 ? '0' : ''}${s}`;
    }

    const statusBadge = document.getElementById('statusBadge');
    function updateStatus(text, dotColor = '#8DA2B5') {
      statusText.textContent = text;
      statusDot.style.backgroundColor = dotColor;
      if (statusBadge) {
        statusBadge.classList.remove('status-pop');
        void statusBadge.offsetWidth;
        statusBadge.classList.add('status-pop');
      }
    }

    function syncPlayIcons() {
      playIcon.classList.toggle('hidden', state.isPlaying);
      pauseIcon.classList.toggle('hidden', !state.isPlaying);
    }

    function updatePlaybackUI() {
      let progress = 0;
      if (state.hasAudio) {
        const dur = htmlAudio.duration || 0;
        const cur = htmlAudio.currentTime || 0;
        currentTimeEl.textContent = formatTime(cur);
        totalTimeEl.textContent = formatTime(dur);
        if (dur > 0) progress = Math.max(0, Math.min(1, cur / dur));
      }
      drawSeekWaveform(progress);
    }

    // Audio Upload & Drag-and-Drop
    const audioInput = document.getElementById('audioInput');
    const dropZone = document.getElementById('dropZone');

    dropZone.addEventListener('click', () => audioInput.click());
    audioInput.addEventListener('change', (e) => {
      if (e.target.files[0]) loadAudioFile(e.target.files[0]);
    });

    dropZone.addEventListener('dragover', (e) => {
      e.preventDefault();
      dropZone.classList.add('dropzone-active');
    });
    dropZone.addEventListener('dragleave', () => dropZone.classList.remove('dropzone-active'));
    dropZone.addEventListener('drop', (e) => {
      e.preventDefault();
      dropZone.classList.remove('dropzone-active');
      if (e.dataTransfer.files[0]) loadAudioFile(e.dataTransfer.files[0]);
    });

    // Custom Logo PNG Upload
    const logoInput = document.getElementById('logoInput');
    const resetLogoBtn = document.getElementById('resetLogoBtn');
    document.getElementById('uploadLogoBtn').addEventListener('click', () => logoInput.click());
    logoInput.addEventListener('change', (e) => {
      const file = e.target.files[0];
      if (!file) return;
      const img = new Image();
      img.onload = () => {
        state.customLogoImg = img;
        resetLogoBtn.classList.remove('hidden');
        updateStatus('Logo PNG kustom diterapkan', '#2B303A');
      };
      img.src = URL.createObjectURL(file);
    });
    resetLogoBtn.addEventListener('click', () => {
      state.customLogoImg = null;
      logoInput.value = '';
      resetLogoBtn.classList.add('hidden');
      updateStatus('Kembali ke logo vektor bawaan', '#8DA2B5');
    });

    // Playback Controls
    document.getElementById('playPauseBtn').addEventListener('click', togglePlayPause);
    /* SoundCloud-Style Waveform Seek Bar Engine */
    const seekWaveState = {
      hoverPct: null,
      isScrubbing: false,
      decodeToken: 0,
      cssW: 0,
      cssH: 0,
    };

    async function extractSeekWaveformPeaks(file) {
      const token = ++seekWaveState.decodeToken;
      try {
        initAudioContext();
        const arrayBuf = await file.arrayBuffer();
        const audioBuf = await audioCtx.decodeAudioData(arrayBuf.slice(0));
        if (token !== seekWaveState.decodeToken) return;

        const numPeaks = 220;
        const peaks = new Float32Array(numPeaks);
        const ch0 = audioBuf.getChannelData(0);
        const ch1 = audioBuf.numberOfChannels > 1 ? audioBuf.getChannelData(1) : null;
        const totalLen = ch0.length;
        const blockSize = Math.max(1, Math.floor(totalLen / numPeaks));
        const stride = Math.max(1, Math.floor(blockSize / 64));

        let maxPeak = 0.001;
        for (let i = 0; i < numPeaks; i++) {
          const start = i * blockSize;
          const end = Math.min(totalLen, start + blockSize);
          let sumSq = 0;
          let count = 0;
          for (let j = start; j < end; j += stride) {
            const s = ch1 ? (ch0[j] + ch1[j]) * 0.5 : ch0[j];
            sumSq += s * s;
            count++;
          }
          const rms = count > 0 ? Math.sqrt(sumSq / count) : 0;
          peaks[i] = rms;
          if (rms > maxPeak) maxPeak = rms;
        }

        // Normalize with gentle dynamic curve so quiet & loud sections look crisp like SoundCloud
        for (let i = 0; i < numPeaks; i++) {
          const norm = Math.pow(peaks[i] / maxPeak, 0.78);
          peaks[i] = Math.max(0.08, Math.min(1, norm));
        }

        state.seekPeaks = peaks;
      } catch (err) {
        console.warn('Gagal decode waveform seek bar:', err);
      }
    }

    function resizeSeekWaveformCanvas() {
      if (!waveformSeekWrap || !waveformSeekCanvas) return;
      const rect = waveformSeekWrap.getBoundingClientRect();
      const w = Math.max(60, Math.round(rect.width));
      const h = Math.max(24, Math.round(rect.height));
      const dpr = Math.min(2, window.devicePixelRatio || 1);
      if (seekWaveState.cssW !== w || seekWaveState.cssH !== h || waveformSeekCanvas.width !== Math.round(w * dpr)) {
        seekWaveState.cssW = w;
        seekWaveState.cssH = h;
        waveformSeekCanvas.width = Math.round(w * dpr);
        waveformSeekCanvas.height = Math.round(h * dpr);
        waveformSeekCtx.setTransform(dpr, 0, 0, dpr, 0, 0);
      }
    }

    function drawSeekWaveform(progress) {
      if (!waveformSeekCanvas || !waveformSeekCtx) return;
      resizeSeekWaveformCanvas();
      const w = seekWaveState.cssW;
      const h = seekWaveState.cssH;
      if (w <= 0 || h <= 0) return;

      waveformSeekCtx.clearRect(0, 0, w, h);

      const isDark = state.uiDark;
      const playedColor = isDark ? '#E8ECF2' : '#2B303A';
      const hoverColor  = isDark ? 'rgba(147, 165, 184, 0.72)' : 'rgba(141, 162, 181, 0.78)';
      const idleColor   = isDark ? 'rgba(147, 165, 184, 0.26)' : 'rgba(43, 48, 58, 0.18)';

      const barW = 2.5;
      const gap = 1.8;
      const step = barW + gap;
      const barCount = Math.max(12, Math.floor((w + gap) / step));
      const totalSpan = barCount * step - gap;
      const offsetX = (w - totalSpan) * 0.5;

      // SoundCloud classic split: ~66% upper bar, 1.5px hairline gap, ~28% mirrored reflection
      const baselineY = Math.round(h * 0.68);
      const maxTopH = Math.max(6, baselineY - 3);
      const maxBotH = Math.max(3, h - baselineY - 3);

      const peaks = state.seekPeaks;
      const hoverPct = seekWaveState.hoverPct;

      for (let i = 0; i < barCount; i++) {
        const t = (i + 0.5) / barCount;
        let amp = 0.16;
        if (peaks && peaks.length) {
          const fIdx = (i / barCount) * (peaks.length - 1);
          const idx0 = Math.floor(fIdx);
          const idx1 = Math.min(peaks.length - 1, idx0 + 1);
          const frac = fIdx - idx0;
          amp = peaks[idx0] * (1 - frac) + peaks[idx1] * frac;
        } else {
          // Subtle minimalist idle placeholder silhouette before audio is uploaded
          amp = 0.16 + 0.22 * Math.abs(Math.sin(t * Math.PI * 5.5)) * Math.sin(t * Math.PI);
        }

        const x = offsetX + i * step;
        const topH = Math.max(2, amp * maxTopH);
        const botH = Math.max(1.5, amp * maxBotH);

        // Determine bar state color (Played / Hover Preview / Unplayed)
        let color = idleColor;
        if (t <= progress) {
          color = playedColor;
        } else if (hoverPct !== null && t <= hoverPct) {
          color = hoverColor;
        }
        // When hovering behind current playhead, softly tint the region right of hover
        if (hoverPct !== null && hoverPct < progress && t > hoverPct && t <= progress) {
          color = hoverColor;
        }

        // Upper main bar
        waveformSeekCtx.fillStyle = color;
        waveformSeekCtx.globalAlpha = 1;
        waveformSeekCtx.beginPath();
        waveformSeekCtx.roundRect(x, baselineY - topH, barW, topH, 1.25);
        waveformSeekCtx.fill();

        // Lower SoundCloud-style soft reflection
        waveformSeekCtx.globalAlpha = 0.34;
        waveformSeekCtx.beginPath();
        waveformSeekCtx.roundRect(x, baselineY + 1.5, barW, botH, 1.25);
        waveformSeekCtx.fill();
      }

      // Subtle vertical hover playhead line
      if (hoverPct !== null) {
        const hx = Math.max(1, Math.min(w - 1, hoverPct * w));
        waveformSeekCtx.globalAlpha = 0.75;
        waveformSeekCtx.fillStyle = playedColor;
        waveformSeekCtx.fillRect(hx - 0.5, 2, 1, h - 4);
      }

      waveformSeekCtx.globalAlpha = 1;
    }

    function getSeekPctFromEvent(e) {
      const rect = waveformSeekWrap.getBoundingClientRect();
      return Math.max(0, Math.min(1, (e.clientX - rect.left) / Math.max(1, rect.width)));
    }

    function updateWaveformHoverTip(pct) {
      if (pct === null || !state.hasAudio || !htmlAudio.duration) {
        waveformHoverTip.classList.add('hidden');
        return;
      }
      waveformHoverTip.classList.remove('hidden');
      waveformHoverTip.textContent = formatTime(pct * htmlAudio.duration);
      const clampedLeft = Math.max(6, Math.min(94, pct * 100));
      waveformHoverTip.style.left = `${clampedLeft}%`;
    }

    function applySeekPct(pct) {
      if (state.hasAudio && htmlAudio.duration > 0) {
        htmlAudio.currentTime = pct * htmlAudio.duration;
        currentTimeEl.textContent = formatTime(htmlAudio.currentTime);
        drawSeekWaveform(pct);
      }
    }

    waveformSeekWrap.addEventListener('pointerdown', (e) => {
      if (e.button !== 0) return;
      if (!state.hasAudio) {
        document.getElementById('audioInput').click();
        return;
      }
      e.preventDefault();
      seekWaveState.isScrubbing = true;
      const pct = getSeekPctFromEvent(e);
      seekWaveState.hoverPct = pct;
      updateWaveformHoverTip(pct);
      applySeekPct(pct);
      try { waveformSeekWrap.setPointerCapture(e.pointerId); } catch (_) {}
    });

    waveformSeekWrap.addEventListener('pointermove', (e) => {
      const pct = getSeekPctFromEvent(e);
      seekWaveState.hoverPct = pct;
      updateWaveformHoverTip(pct);
      if (seekWaveState.isScrubbing) {
        applySeekPct(pct);
      }
    });

    function endWaveformScrub(e) {
      if (!seekWaveState.isScrubbing) return;
      seekWaveState.isScrubbing = false;
      try { waveformSeekWrap.releasePointerCapture(e.pointerId); } catch (_) {}
    }
    waveformSeekWrap.addEventListener('pointerup', endWaveformScrub);
    waveformSeekWrap.addEventListener('pointercancel', endWaveformScrub);

    waveformSeekWrap.addEventListener('pointerleave', () => {
      if (!seekWaveState.isScrubbing) {
        seekWaveState.hoverPct = null;
        updateWaveformHoverTip(null);
      }
    });

    if (typeof ResizeObserver !== 'undefined') {
      new ResizeObserver(() => {
        const dur = htmlAudio.duration || 0;
        const pct = (state.hasAudio && dur > 0) ? (htmlAudio.currentTime / dur) : 0;
        drawSeekWaveform(pct);
      }).observe(waveformSeekWrap);
    }
    document.getElementById('volumeSlider').addEventListener('input', (e) => {
      if (masterGain) masterGain.gain.value = parseFloat(e.target.value);
    });

    const loopToggleBtn = document.getElementById('loopToggleBtn');
    function syncLoopUI() {
      htmlAudio.loop = state.loopPreview;
      loopToggleBtn.classList.toggle('active', state.loopPreview);
      loopToggleBtn.setAttribute('aria-pressed', String(state.loopPreview));
    }
    loopToggleBtn.addEventListener('click', () => {
      state.loopPreview = !state.loopPreview;
      syncLoopUI();
      updateStatus(state.loopPreview ? 'Loop preview aktif' : 'Loop preview mati', '#8DA2B5');
    });
    syncLoopUI();

    // Text Inputs
    document.getElementById('songTitleInput').addEventListener('input', (e) => {
      state.songTitle = e.target.value;
    });
    document.getElementById('artistInput').addEventListener('input', (e) => {
      state.artistName = e.target.value;
    });
    document.getElementById('tagInput').addEventListener('input', (e) => {
      state.handle = e.target.value;
    });

    // Visualizer Style Switcher
    document.querySelectorAll('.style-btn').forEach(btn => {
      btn.addEventListener('click', () => {
        state.style = btn.dataset.style;
        document.querySelectorAll('.style-btn').forEach(b => b.classList.remove('active'));
        btn.classList.add('active');
        // Align circle visualizer neatly onto logo position when switched to circle
        if (state.style === 'circle') {
          state.layout.visualizer.x = state.layout.logo.x;
          state.layout.visualizer.y = state.layout.logo.y;
        } else if (Math.abs(state.layout.visualizer.y - state.layout.logo.y) < 0.05) {
          state.layout.visualizer.y = state.ratio === '9:16' ? 0.62 : 0.64;
        }
      });
    });

    // Interactive Move, Resize & Hide Controls (Sidebar + Direct Canvas Dragging)
    const elScaleSlider = document.getElementById('elScaleSlider');
    const elScaleVal = document.getElementById('elScaleVal');
    const selectedElName = document.getElementById('selectedElName');
    const toggleElVisBtn = document.getElementById('toggleElVisBtn');
    const toggleElVisLabel = document.getElementById('toggleElVisLabel');
    const eyeShowIcon = document.getElementById('eyeShowIcon');
    const eyeHideIcon = document.getElementById('eyeHideIcon');
    const toggleAllMotifsBtn = document.getElementById('toggleAllMotifsBtn');

    function syncMotifBulkBtn() {
      const anyVisible = ['motif1', 'motif2', 'motif3', 'motif4'].some(k => state.visible[k]);
      toggleAllMotifsBtn.textContent = anyVisible ? 'Hide Hiasan' : 'Show Hiasan';
    }

    function syncElementControlUI(elKey) {
      if (!elKey || !state.layout[elKey]) return;
      state.activeControlEl = elKey;
      selectedElName.textContent = EL_LABELS[elKey];
      const sc = state.layout[elKey].scale;
      elScaleSlider.value = sc;
      elScaleVal.textContent = `${Math.round(sc * 100)}%`;

      const isVis = !!state.visible[elKey];
      toggleElVisLabel.textContent = isVis ? 'Tampil' : 'Disembunyikan';
      eyeShowIcon.classList.toggle('hidden', !isVis);
      eyeHideIcon.classList.toggle('hidden', isVis);
      toggleElVisBtn.classList.toggle('active', !isVis);

      document.querySelectorAll('.el-select-btn').forEach(b => {
        const k = b.dataset.el;
        b.classList.toggle('active', k === elKey);
        b.classList.toggle('el-hidden', !state.visible[k]);
      });
      syncMotifBulkBtn();
    }

    document.querySelectorAll('.el-select-btn').forEach(btn => {
      btn.addEventListener('click', () => {
        const key = btn.dataset.el;
        state.selectedEl = state.visible[key] ? key : null;
        syncElementControlUI(key);
      });
    });

    toggleElVisBtn.addEventListener('click', () => {
      const key = state.activeControlEl || 'visualizer';
      state.visible[key] = !state.visible[key];
      state.selectedEl = state.visible[key] ? key : null;
      syncElementControlUI(key);
    });

    toggleAllMotifsBtn.addEventListener('click', () => {
      const keys = ['motif1', 'motif2', 'motif3', 'motif4'];
      const anyVisible = keys.some(k => state.visible[k]);
      const nextVis = !anyVisible;
      keys.forEach(k => { state.visible[k] = nextVis; });
      if (!nextVis && keys.includes(state.selectedEl)) state.selectedEl = null;
      // Sync Intro & Outro visual settings if present in preset
      if (typeof data.introEnabled === 'boolean') {
        state.introEnabled = data.introEnabled;
        document.getElementById('introToggleBtn').classList.toggle('active', state.introEnabled);
      }
      if (typeof data.introDuration === 'number') {
        state.introDuration = data.introDuration;
        document.getElementById('introDurSlider').value = data.introDuration;
        document.getElementById('introDurVal').textContent = `${data.introDuration.toFixed(1)}s`;
      }
      if (typeof data.outroEnabled === 'boolean') {
        state.outroEnabled = data.outroEnabled;
        document.getElementById('outroToggleBtn').classList.toggle('active', state.outroEnabled);
      }
      if (typeof data.outroDuration === 'number') {
        state.outroDuration = data.outroDuration;
        document.getElementById('outroDurSlider').value = data.outroDuration;
        document.getElementById('outroDurVal').textContent = `${data.outroDuration.toFixed(1)}s`;
      }
      if (typeof data.introOutroBlur === 'number') {
        state.introOutroBlur = data.introOutroBlur;
        document.getElementById('ioBlurSlider').value = data.introOutroBlur;
        document.getElementById('ioBlurVal').textContent = `${data.introOutroBlur} px`;
      }
      if (typeof data.introOutroArtistText === 'string') {
        state.introOutroArtistText = data.introOutroArtistText;
        document.getElementById('ioArtistInput').value = data.introOutroArtistText;
      }

      syncElementControlUI(state.activeControlEl);
    });

    elScaleSlider.addEventListener('input', (e) => {
      const key = state.activeControlEl || 'visualizer';
      const val = parseFloat(e.target.value);
      state.layout[key].scale = val;
      if (state.visible[key]) state.selectedEl = key;
      elScaleVal.textContent = `${Math.round(val * 100)}%`;
    });

    document.getElementById('waveWidthSlider').addEventListener('input', (e) => {
      state.waveWidth = parseInt(e.target.value, 10);
      document.getElementById('waveWidthVal').textContent = `${state.waveWidth}%`;
    });

    document.getElementById('waveThickSlider').addEventListener('input', (e) => {
      state.waveThickness = parseFloat(e.target.value);
      document.getElementById('waveThickVal').textContent = `${state.waveThickness.toFixed(1)}x`;
    });

    const COLOR_BINDINGS = [
      ['colorTitle', 'title'],
      ['colorArtist', 'artist'],
      ['colorTag', 'tag'],
      ['colorVisualizer', 'visualizer'],
      ['colorProgress', 'progress'],
      ['colorLogo', 'logo'],
      ['colorMotif1', 'motif1'],
      ['colorMotif2', 'motif2'],
      ['colorMotif3', 'motif3'],
      ['colorMotif4', 'motif4'],
    ];

    COLOR_BINDINGS.forEach(([inputId, key]) => {
      const inp = document.getElementById(inputId);
      if (!inp) return;
      inp.addEventListener('input', (e) => {
        state.customColors[key] = e.target.value;
      });
    });

    document.getElementById('resetColorsBtn').addEventListener('click', () => {
      Object.keys(state.customColors).forEach((k) => { state.customColors[k] = null; });
      document.getElementById('colorTitle').value = '#2B303A';
      document.getElementById('colorArtist').value = '#8DA2B5';
      document.getElementById('colorTag').value = '#8DA2B5';
      document.getElementById('colorVisualizer').value = '#2B303A';
      document.getElementById('colorProgress').value = '#2B303A';
      document.getElementById('colorLogo').value = '#2B303A';
      ['colorMotif1', 'colorMotif2', 'colorMotif3', 'colorMotif4'].forEach((id) => {
        document.getElementById(id).value = '#8DA2B5';
      });
      state.textStrokeColor = '#14171C';
      state.fxGlowColor = '#8DA2B5';
      document.getElementById('visStrokeColor').value = '#14171C';
      document.getElementById('visGlowColor').value = '#8DA2B5';
      updateStatus('Warna teks & elemen kembali ke tema otomatis', '#8DA2B5');
    });

    document.getElementById('resetLayoutBtn').addEventListener('click', () => {
      state.layout = getDefaultLayout(state.ratio, state.style);
      state.visible = getDefaultVisible();
      state.waveWidth = 64;
      state.waveThickness = 1.0;
      document.getElementById('waveWidthSlider').value = 64;
      document.getElementById('waveWidthVal').textContent = '64%';
      document.getElementById('waveThickSlider').value = 1.0;
      document.getElementById('waveThickVal').textContent = '1.0x';
      syncElementControlUI(state.activeControlEl);
      updateStatus('Tata letak, ukuran & visibilitas direset ke default', '#8DA2B5');
    });

    // Direct Canvas Pointer Interactions (Move & Corner Resize)
    function getCanvasPoint(e) {
      const rect = canvas.getBoundingClientRect();
      return {
        x: ((e.clientX - rect.left) / rect.width) * canvas.width,
        y: ((e.clientY - rect.top) / rect.height) * canvas.height,
      };
    }

    function isNearResizeHandle(pt, elKey) {
      if (!state.visible[elKey]) return false;
      const b = elementBoxes[elKey];
      if (!b || !b.w) return false;
      const resScale = Math.min(canvas.width, canvas.height) / 1080;
      const pad = 12 * resScale;
      const hx = b.x + b.w + pad;
      const hy = b.y + b.h + pad;
      const hitR = 22 * resScale;
      return Math.hypot(pt.x - hx, pt.y - hy) <= hitR;
    }

    function hitTestElement(pt) {
      const resScale = Math.min(canvas.width, canvas.height) / 1080;
      const pad = 14 * resScale;
      // Check top-most visible elements first
      const order = ['logo', 'title', 'tag', 'progress', 'motif1', 'motif2', 'motif3', 'motif4', 'visualizer'];
      for (const key of order) {
        if (!state.visible[key]) continue;
        const b = elementBoxes[key];
        if (b && b.w > 0 && pt.x >= b.x - pad && pt.x <= b.x + b.w + pad && pt.y >= b.y - pad && pt.y <= b.y + b.h + pad) {
          return key;
        }
      }
      return null;
    }

    canvas.addEventListener('pointerdown', (e) => {
      if (state.isRendering) return;
      if (state.previewZoom > 1 && (e.ctrlKey || e.button === 1)) return;
      const pt = getCanvasPoint(e);

      // 1. Check resize handle of currently selected element
      if (state.selectedEl && isNearResizeHandle(pt, state.selectedEl)) {
        const key = state.selectedEl;
        dragState.mode = 'resize';
        dragState.target = key;
        dragState.startX = pt.x;
        dragState.startY = pt.y;
        dragState.origScale = state.layout[key].scale;
        canvas.setPointerCapture(e.pointerId);
        canvas.style.cursor = 'nwse-resize';
        return;
      }

      // 2. Check element body hit for moving
      const hit = hitTestElement(pt);
      if (hit) {
        state.selectedEl = hit;
        syncElementControlUI(hit);
        dragState.mode = 'move';
        dragState.target = hit;
        dragState.startX = pt.x;
        dragState.startY = pt.y;
        dragState.origX = state.layout[hit].x;
        dragState.origY = state.layout[hit].y;
        canvas.setPointerCapture(e.pointerId);
        canvas.style.cursor = 'grabbing';
      } else {
        state.selectedEl = null;
      }
    });

    canvas.addEventListener('pointermove', (e) => {
      if (state.isRendering) return;
      if (state.previewZoom > 1 && e.ctrlKey && !dragState.mode) return;
      const pt = getCanvasPoint(e);

      if (dragState.mode === 'move' && dragState.target) {
        const key = dragState.target;
        let nx = dragState.origX + (pt.x - dragState.startX) / canvas.width;
        let ny = dragState.origY + (pt.y - dragState.startY) / canvas.height;

        // Magnetic center snap on X axis
        if (Math.abs(nx - 0.5) < 0.014) {
          nx = 0.5;
          dragState.snappedX = true;
        } else {
          dragState.snappedX = false;
        }

        state.layout[key].x = Math.max(0.02, Math.min(0.98, nx));
        state.layout[key].y = Math.max(0.02, Math.min(0.98, ny));
        return;
      }

      if (dragState.mode === 'resize' && dragState.target) {
        const key = dragState.target;
        const cx = state.layout[key].x * canvas.width;
        const cy = state.layout[key].y * canvas.height;
        const d0 = Math.max(20, Math.hypot(dragState.startX - cx, dragState.startY - cy));
        const d1 = Math.max(10, Math.hypot(pt.x - cx, pt.y - cy));
        const nextScale = Math.max(0.35, Math.min(2.5, dragState.origScale * (d1 / d0)));
        state.layout[key].scale = Math.round(nextScale * 20) / 20;
        syncElementControlUI(key);
        return;
      }

      // Hover cursor feedback
      if (state.selectedEl && isNearResizeHandle(pt, state.selectedEl)) {
        canvas.style.cursor = 'nwse-resize';
      } else if (hitTestElement(pt)) {
        canvas.style.cursor = 'grab';
      } else {
        canvas.style.cursor = 'default';
      }
    });

    function endCanvasDrag(e) {
      if (dragState.mode) {
        dragState.mode = null;
        dragState.target = null;
        dragState.snappedX = false;
        canvas.style.cursor = 'default';
        try { canvas.releasePointerCapture(e.pointerId); } catch (_) {}
      }
    }
    canvas.addEventListener('pointerup', endCanvasDrag);
    canvas.addEventListener('pointercancel', endCanvasDrag);

    // Sensitivity Slider
    document.getElementById('sensSlider').addEventListener('input', (e) => {
      state.sensitivity = parseFloat(e.target.value);
      document.getElementById('sensValue').textContent = `${state.sensitivity.toFixed(1)}x`;
    });

    // Smoothing Slider (0.00 - 0.95)
    document.getElementById('smoothSlider').addEventListener('input', (e) => {
      state.smoothing = parseFloat(e.target.value);
      document.getElementById('smoothVal').textContent = state.smoothing.toFixed(2);
      if (analyser) {
        analyser.smoothingTimeConstant = state.smoothing;
      }
    });

    // Frequency Range Helpers & Controls
    function formatHz(hz) {
      return hz >= 1000 ? `${(hz / 1000).toFixed(1)} kHz` : `${hz} Hz`;
    }

    function updateFreqUI() {
      document.getElementById('minFreqSlider').value = state.minFreq;
      document.getElementById('maxFreqSlider').value = state.maxFreq;
      document.getElementById('minFreqVal').textContent = formatHz(state.minFreq);
      document.getElementById('maxFreqVal').textContent = formatHz(state.maxFreq);
      document.getElementById('freqWindowLabel').textContent = `${formatHz(state.minFreq)} – ${formatHz(state.maxFreq)}`;
    }

    document.getElementById('minFreqSlider').addEventListener('input', (e) => {
      let val = parseInt(e.target.value, 10);
      if (val >= state.maxFreq - 100) val = Math.max(20, state.maxFreq - 100);
      state.minFreq = val;
      document.querySelectorAll('.freq-preset').forEach(b => b.classList.remove('active'));
      updateFreqUI();
    });

    document.getElementById('maxFreqSlider').addEventListener('input', (e) => {
      let val = parseInt(e.target.value, 10);
      if (val <= state.minFreq + 100) val = Math.min(20000, state.minFreq + 100);
      state.maxFreq = val;
      document.querySelectorAll('.freq-preset').forEach(b => b.classList.remove('active'));
      updateFreqUI();
    });

    // 5-Band Visual EQ Sliders, Presets & Mini Curve
    const eqSliders = document.querySelectorAll('.eq-slider');
    const eqCurveLine = document.getElementById('eqCurveLine');
    const eqCurveFill = document.getElementById('eqCurveFill');

    function renderEqCurve() {
      const w = 240, h = 42, padY = 5;
      const pts = state.eqBands.map((val, idx) => {
        const x = (idx / 4) * (w - 16) + 8;
        const norm = Math.max(0, Math.min(2.5, val)) / 2.5;
        const y = (h - padY) - norm * (h - padY * 2);
        return [x, y];
      });

      let d = `M ${pts[0][0].toFixed(1)} ${pts[0][1].toFixed(1)}`;
      for (let i = 0; i < pts.length - 1; i++) {
        const [x0, y0] = pts[i];
        const [x1, y1] = pts[i + 1];
        const cx = ((x0 + x1) * 0.5).toFixed(1);
        d += ` C ${cx} ${y0.toFixed(1)}, ${cx} ${y1.toFixed(1)}, ${x1.toFixed(1)} ${y1.toFixed(1)}`;
      }
      eqCurveLine.setAttribute('d', d);
      eqCurveFill.setAttribute('d', `${d} L ${pts[4][0].toFixed(1)} ${h} L ${pts[0][0].toFixed(1)} ${h} Z`);
    }

    function syncEqUI() {
      eqSliders.forEach((sl) => {
        const idx = parseInt(sl.dataset.band, 10);
        const val = state.eqBands[idx];
        sl.value = val;
        const lbl = document.getElementById(`eqVal${idx}`);
        if (lbl) lbl.textContent = `${val.toFixed(1)}x`;
      });
      renderEqCurve();
    }

    eqSliders.forEach((sl) => {
      sl.addEventListener('input', (e) => {
        const idx = parseInt(sl.dataset.band, 10);
        const val = parseFloat(e.target.value);
        state.eqBands[idx] = val;
        const lbl = document.getElementById(`eqVal${idx}`);
        if (lbl) lbl.textContent = `${val.toFixed(1)}x`;
        document.querySelectorAll('.eq-preset').forEach(b => b.classList.remove('active'));
        renderEqCurve();
      });
    });

    document.querySelectorAll('.eq-preset').forEach((btn) => {
      btn.addEventListener('click', () => {
        const vals = btn.dataset.eq.split(',').map(Number);
        if (vals.length === 5) {
          state.eqBands = vals;
          document.querySelectorAll('.eq-preset').forEach(b => b.classList.remove('active'));
          btn.classList.add('active');
          syncEqUI();
        }
      });
    });

    document.getElementById('resetEqBtn').addEventListener('click', () => {
      state.eqBands = [1.0, 1.0, 1.0, 1.0, 1.0];
      document.querySelectorAll('.eq-preset').forEach(b => {
        b.classList.toggle('active', b.dataset.eq === '1,1,1,1,1');
      });
      syncEqUI();
    });

    syncEqUI();

    document.querySelectorAll('.freq-preset').forEach(btn => {
      btn.addEventListener('click', () => {
        state.minFreq = parseInt(btn.dataset.min, 10);
        state.maxFreq = parseInt(btn.dataset.max, 10);
        document.querySelectorAll('.freq-preset').forEach(b => b.classList.remove('active'));
        btn.classList.add('active');
        updateFreqUI();
      });
    });

    // FPS Selector (Capped at 60 FPS)
    document.querySelectorAll('.fps-btn').forEach(btn => {
      btn.addEventListener('click', () => {
        if (state.isRendering) return;
        state.fps = Math.min(60, parseInt(btn.dataset.fps, 10));
        document.querySelectorAll('.fps-btn').forEach(b => b.classList.remove('active'));
        btn.classList.add('active');
      });
    });

    // Foreground Ink Toggle (Light vs Dark Text & Icons)
    const darkBtn = document.getElementById('darkCanvasToggle');
    function syncForegroundBtn() {
      darkBtn.textContent = `Teks & Ikon: ${state.darkCanvas ? 'Terang' : 'Gelap'}`;
      darkBtn.classList.toggle('active', state.darkCanvas);
    }
    darkBtn.addEventListener('click', () => {
      state.darkCanvas = !state.darkCanvas;
      syncForegroundBtn();
    });

    const visFrameToggle = document.getElementById('visFrameToggle');
    if (visFrameToggle) {
      visFrameToggle.addEventListener('click', () => {
        state.showFrame = !state.showFrame;
        visFrameToggle.classList.toggle('active', state.showFrame);
      });
    }

    // Background Color Swatches & Custom Color Picker
    const bgColorPicker = document.getElementById('bgColorPicker');
    document.querySelectorAll('.bg-swatch').forEach(btn => {
      btn.addEventListener('click', () => {
        state.bgColor = btn.dataset.bg;
        state.darkCanvas = btn.dataset.light === 'true';
        bgColorPicker.value = state.bgColor;
        syncForegroundBtn();
      });
    });
    bgColorPicker.addEventListener('input', (e) => {
      state.bgColor = e.target.value;
    });

    // Custom Background Image Upload, Blur & Dim Overlay
    const bgInput = document.getElementById('bgInput');
    const resetBgBtn = document.getElementById('resetBgBtn');
    const bgImageControls = document.getElementById('bgImageControls');

    document.getElementById('uploadBgBtn').addEventListener('click', () => bgInput.click());
    bgInput.addEventListener('change', (e) => {
      const file = e.target.files[0];
      if (!file) return;
      const img = new Image();
      img.onload = () => {
        state.bgImage = img;
        resetBgBtn.classList.remove('hidden');
        bgImageControls.classList.remove('hidden');
        updateStatus('Gambar background diterapkan', '#2B303A');
      };
      img.src = URL.createObjectURL(file);
    });
    resetBgBtn.addEventListener('click', () => {
      state.bgImage = null;
      bgInput.value = '';
      resetBgBtn.classList.add('hidden');
      bgImageControls.classList.add('hidden');
      updateStatus('Background kembali ke warna solid', '#8DA2B5');
    });

    document.getElementById('bgBlurSlider').addEventListener('input', (e) => {
      state.bgBlur = parseInt(e.target.value, 10);
      document.getElementById('bgBlurVal').textContent = `${state.bgBlur} px`;
    });
    document.getElementById('bgDimSlider').addEventListener('input', (e) => {
      state.bgDim = parseInt(e.target.value, 10);
      document.getElementById('bgDimVal').textContent = `${state.bgDim}%`;
    });

    // Aspect Ratio Switcher
    document.querySelectorAll('.ratio-btn').forEach(btn => {
      btn.addEventListener('click', () => {
        if (state.isRendering) return;
        state.ratio = btn.dataset.ratio;
        applyCanvasResolution();
        document.querySelectorAll('.ratio-btn').forEach(b => b.classList.remove('active'));
        btn.classList.add('active');
      });
    });

    // Reusable Custom Bouncy Popup Dropdown Factory (matches Preset Selector)
    function createCustomDropdown({ wrapId, triggerId, labelId, chevronId, panelId, options, initialValue, onSelect }) {
      const wrap = document.getElementById(wrapId);
      const trigger = document.getElementById(triggerId);
      const labelEl = document.getElementById(labelId);
      const chevron = document.getElementById(chevronId);
      const panel = document.getElementById(panelId);
      let currentVal = String(initialValue);
      let isOpen = false;

      function setOpen(open) {
        isOpen = open;
        panel.classList.toggle('is-open', open);
        trigger.setAttribute('aria-expanded', String(open));
        if (chevron) chevron.style.transform = open ? 'rotate(180deg)' : '';
      }

      function render() {
        panel.innerHTML = '';
        let activeOpt = options[0];
        options.forEach((opt) => {
          const valStr = String(opt.value);
          const isActive = valStr === currentVal;
          if (isActive) activeOpt = opt;
          const btn = document.createElement('button');
          btn.type = 'button';
          btn.setAttribute('role', 'option');
          btn.setAttribute('aria-selected', String(isActive));
          btn.className = `preset-menu-item w-full px-2.5 py-1.5 rounded-lg text-left text-xs text-[#2B303A] flex items-center justify-between gap-2 cursor-pointer${isActive ? ' active' : ''}`;
          const fontStyleAttr = opt.fontCSS ? ` style="font-family: ${opt.fontCSS.replace(/"/g, '&quot;')};"` : '';
          btn.innerHTML = `
            <span class="truncate"${fontStyleAttr}>${opt.label}</span>
            ${isActive ? '<svg class="w-3.5 h-3.5 text-[#2B303A] shrink-0" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round"><polyline points="20 6 9 17 4 12"/></svg>' : ''}
          `;
          btn.addEventListener('click', () => {
            currentVal = valStr;
            render();
            setOpen(false);
            if (onSelect) onSelect(opt.value, opt);
          });
          panel.appendChild(btn);
        });
        if (activeOpt && labelEl) labelEl.textContent = activeOpt.shortLabel || activeOpt.label;
      }

      trigger.addEventListener('click', (e) => {
        e.stopPropagation();
        setOpen(!isOpen);
      });
      document.addEventListener('click', (e) => {
        if (isOpen && !wrap.contains(e.target)) setOpen(false);
      });
      document.addEventListener('keydown', (e) => {
        if (e.key === 'Escape' && isOpen) setOpen(false);
      });

      render();
      return {
        setValue(val) {
          currentVal = String(val);
          render();
        },
        setOptions(newOpts) {
          options = newOpts;
          render();
        },
        getValue() {
          return currentVal;
        },
      };
    }

    const videoBitrateDropdown = createCustomDropdown({
      wrapId: 'videoBitrateWrap',
      triggerId: 'videoBitrateTriggerBtn',
      labelId: 'videoBitrateTriggerLabel',
      chevronId: 'videoBitrateChevron',
      panelId: 'videoBitrateMenuPanel',
      initialValue: state.videoBitrate,
      options: [
        { value: 4000000,  label: '4 Mbps (Hemat)' },
        { value: 8000000,  label: '8 Mbps (FHD Standar)' },
        { value: 15000000, label: '15 Mbps (Tinggi)' },
        { value: 25000000, label: '25 Mbps (4K Ultra)' },
        { value: 40000000, label: '40 Mbps (4K Master)' },
      ],
      onSelect: (val) => { state.videoBitrate = Number(val); },
    });

    const audioBitrateDropdown = createCustomDropdown({
      wrapId: 'audioBitrateWrap',
      triggerId: 'audioBitrateTriggerBtn',
      labelId: 'audioBitrateTriggerLabel',
      chevronId: 'audioBitrateChevron',
      panelId: 'audioBitrateMenuPanel',
      initialValue: state.audioBitrate,
      options: [
        { value: 128000, label: '128 kbps (AAC)' },
        { value: 192000, label: '192 kbps (Standar)' },
        { value: 256000, label: '256 kbps (Tinggi)' },
        { value: 320000, label: '320 kbps (Studio)' },
      ],
      onSelect: (val) => { state.audioBitrate = Number(val); },
    });

    const visFontDropdown = createCustomDropdown({
      wrapId: 'visFontWrap',
      triggerId: 'visFontTriggerBtn',
      labelId: 'visFontTriggerLabel',
      chevronId: 'visFontChevron',
      panelId: 'visFontMenuPanel',
      initialValue: state.fontFamily,
      options: FONT_DROPDOWN_OPTIONS,
      onSelect: (val) => {
        state.fontFamily = val;
        if (document.fonts && document.fonts.load) {
          document.fonts.load(`600 32px ${getCanvasFontCSS(val)}`).catch(() => {});
        }
      },
    });

    function syncVisTextFxUI() {
      document.getElementById('visBoldBtn').classList.toggle('active', state.textBold);
      document.getElementById('visItalicBtn').classList.toggle('active', state.textItalic);
      document.getElementById('visStrokeBtn').classList.toggle('active', state.textStroke);
      document.getElementById('visGlowBtn').classList.toggle('active', state.fxGlow);
      document.getElementById('visShadowBtn').classList.toggle('active', state.fxShadow);
      document.getElementById('visStrokeColor').value = state.textStrokeColor;
      document.getElementById('visGlowColor').value = state.fxGlowColor;
      document.getElementById('visSpacingSlider').value = state.textSpacing;
      document.getElementById('visSpacingVal').textContent = `${state.textSpacing} px`;
      document.getElementById('visFxPowerSlider').value = state.fxPower;
      document.getElementById('visFxPowerVal').textContent = `${state.fxPower} px`;
    }

    document.getElementById('visBoldBtn').addEventListener('click', () => { state.textBold = !state.textBold; syncVisTextFxUI(); });
    document.getElementById('visItalicBtn').addEventListener('click', () => { state.textItalic = !state.textItalic; syncVisTextFxUI(); });
    document.getElementById('visStrokeBtn').addEventListener('click', () => { state.textStroke = !state.textStroke; syncVisTextFxUI(); });
    document.getElementById('visGlowBtn').addEventListener('click', () => { state.fxGlow = !state.fxGlow; syncVisTextFxUI(); });
    document.getElementById('visShadowBtn').addEventListener('click', () => { state.fxShadow = !state.fxShadow; syncVisTextFxUI(); });
    document.getElementById('visStrokeColor').addEventListener('input', (e) => { state.textStrokeColor = e.target.value; });
    document.getElementById('visGlowColor').addEventListener('input', (e) => { state.fxGlowColor = e.target.value; });
    document.getElementById('visSpacingSlider').addEventListener('input', (e) => {
      state.textSpacing = parseFloat(e.target.value);
      document.getElementById('visSpacingVal').textContent = `${state.textSpacing} px`;
    });
    document.getElementById('visFxPowerSlider').addEventListener('input', (e) => {
      state.fxPower = parseInt(e.target.value, 10);
      document.getElementById('visFxPowerVal').textContent = `${state.fxPower} px`;
    });

    // Resolution Switcher (720p HD / 1080p FHD / 4K UHD)
    document.querySelectorAll('.res-btn').forEach(btn => {
      btn.addEventListener('click', () => {
        if (state.isRendering) return;
        state.resolution = parseInt(btn.dataset.res, 10);
        applyCanvasResolution();
        document.querySelectorAll('.res-btn').forEach(b => b.classList.remove('active'));
        btn.classList.add('active');

        // Auto-suggest matching video bitrate when switching resolution
        let nextVbr = 8000000;
        if (state.resolution === 720) nextVbr = 4000000;
        else if (state.resolution === 1080) nextVbr = 8000000;
        else if (state.resolution === 2160) nextVbr = 25000000;
        state.videoBitrate = nextVbr;
        videoBitrateDropdown.setValue(nextVbr);
      });
    });

    // Direct Offline Render & Cancel Buttons
    document.getElementById('renderExportBtn').addEventListener('click', renderVideoOffline);
    document.getElementById('cancelRenderBtn').addEventListener('click', () => {
      state.renderCancelled = true;
    });

    // Dark Menu / Light Menu Toggle for App UI
    const uiThemeToggle = document.getElementById('uiThemeToggle');
    const uiMoonIcon = document.getElementById('uiMoonIcon');
    const uiSunIcon = document.getElementById('uiSunIcon');
    const uiThemeLabel = document.getElementById('uiThemeLabel');

    function applyUITheme(isDark) {
      state.uiDark = isDark;
      document.documentElement.setAttribute('data-ui-theme', isDark ? 'dark' : 'light');
      uiMoonIcon.classList.toggle('hidden', isDark);
      uiSunIcon.classList.toggle('hidden', !isDark);
      uiThemeLabel.textContent = isDark ? 'Light Menu' : 'Dark Menu';
    }

    uiThemeToggle.addEventListener('click', () => {
      applyUITheme(!state.uiDark);
    });

    // UI Scale Selector (scales all rem-based UI cleanly without affecting canvas pointer coords)
    const uiScaleDropdown = createCustomDropdown({
      wrapId: 'uiScaleDropdownWrap',
      triggerId: 'uiScaleTriggerBtn',
      labelId: 'uiScaleTriggerLabel',
      chevronId: 'uiScaleTriggerChevron',
      panelId: 'uiScaleMenuPanel',
      initialValue: 1,
      options: [
        { value: 0.75, label: '75%' },
        { value: 0.85, label: '85%' },
        { value: 0.9,  label: '90%' },
        { value: 1,    label: '100%' },
        { value: 1.1,  label: '110%' },
        { value: 1.25, label: '125%' },
      ],
      onSelect: (val) => applyUIScale(val),
    });

    function applyUIScale(scale) {
      const clamped = Math.max(0.75, Math.min(1.25, parseFloat(scale) || 1));
      state.uiScale = clamped;
      document.documentElement.style.fontSize = `${16 * clamped}px`;
      uiScaleDropdown.setValue(clamped);
      try { localStorage.setItem('kumori_ui_scale', String(clamped)); } catch (_) {}
    }

    // Restore saved UI scale if present
    try {
      const savedScale = localStorage.getItem('kumori_ui_scale');
      if (savedScale) applyUIScale(savedScale);
    } catch (_) {}

    // Preview Zoom (3 Tingkat: 1x, 1.5x, 2x) & Fullscreen Toggle
    const canvasStage = document.getElementById('canvasStage');
    const canvasViewport = document.getElementById('canvasViewport');
    const fullscreenBtn = document.getElementById('fullscreenBtn');
    const fsEnterIcon = document.getElementById('fsEnterIcon');
    const fsExitIcon = document.getElementById('fsExitIcon');

    function applyPreviewZoom(zoomLevel) {
      state.previewZoom = zoomLevel;
      const isFS = document.fullscreenElement === canvasStage;
      const customH = (!isFS && state.customStageH) ? Math.max(160, state.customStageH - 64) : null;
      const maxH = isFS ? (window.innerHeight - 84) : (customH || Math.round(window.innerHeight * 0.70));
      const maxW = Math.max(240, canvasViewport.clientWidth - 4);
      const aspect = canvas.width / canvas.height;

      // Compute 1x fitted width based on container bounds and canvas aspect ratio
      let fitW = maxW;
      let fitH = fitW / aspect;
      if (fitH > maxH) {
        fitH = maxH;
        fitW = fitH * aspect;
      }

      if (zoomLevel <= 1) {
        canvas.style.width = '';
        canvas.style.height = '';
        canvas.style.maxWidth = '100%';
        canvas.style.maxHeight = isFS ? 'calc(100vh - 5.25rem)' : (customH ? `${customH}px` : '70vh');
      } else {
        canvas.style.maxWidth = 'none';
        canvas.style.maxHeight = 'none';
        canvas.style.width = `${Math.round(fitW * zoomLevel)}px`;
        canvas.style.height = `${Math.round(fitH * zoomLevel)}px`;
      }

      document.querySelectorAll('.zoom-btn').forEach(b => {
        b.classList.toggle('active', parseFloat(b.dataset.zoom) === zoomLevel);
      });
    }

    const ZOOM_LEVELS = [1, 1.5, 2];

    document.querySelectorAll('.zoom-btn').forEach(btn => {
      btn.addEventListener('click', () => {
        applyPreviewZoom(parseFloat(btn.dataset.zoom));
      });
    });

    // Scroll mouse di area preview untuk zoom in / zoom out (1x <-> 1.5x <-> 2x)
    let lastWheelZoomTime = 0;
    canvasViewport.addEventListener('wheel', (e) => {
      if (state.isRendering) return;
      e.preventDefault();
      const now = performance.now();
      if (now - lastWheelZoomTime < 120) return;

      const curIdx = ZOOM_LEVELS.indexOf(state.previewZoom);
      const safeIdx = curIdx === -1 ? 0 : curIdx;
      const nextIdx = e.deltaY < 0
        ? Math.min(ZOOM_LEVELS.length - 1, safeIdx + 1)
        : Math.max(0, safeIdx - 1);

      if (nextIdx !== safeIdx) {
        lastWheelZoomTime = now;
        const prevW = canvas.clientWidth || 1;
        const prevH = canvas.clientHeight || 1;
        const rect = canvasViewport.getBoundingClientRect();
        const relX = (canvasViewport.scrollLeft + (e.clientX - rect.left)) / prevW;
        const relY = (canvasViewport.scrollTop + (e.clientY - rect.top)) / prevH;

        applyPreviewZoom(ZOOM_LEVELS[nextIdx]);

        if (ZOOM_LEVELS[nextIdx] > 1) {
          const newW = canvas.clientWidth || prevW;
          const newH = canvas.clientHeight || prevH;
          canvasViewport.scrollLeft = Math.max(0, relX * newW - (e.clientX - rect.left));
          canvasViewport.scrollTop = Math.max(0, relY * newH - (e.clientY - rect.top));
        }
      }
    }, { passive: false });

    fullscreenBtn.addEventListener('click', async () => {
      try {
        if (document.fullscreenElement === canvasStage) {
          await document.exitFullscreen();
        } else {
          await canvasStage.requestFullscreen();
        }
      } catch (err) {
        console.error('Fullscreen error:', err);
      }
    });

    document.addEventListener('fullscreenchange', () => {
      const isFS = document.fullscreenElement === canvasStage;
      fsEnterIcon.classList.toggle('hidden', isFS);
      fsExitIcon.classList.toggle('hidden', !isFS);
      fullscreenBtn.title = isFS ? 'Keluar Layar Penuh (Esc)' : 'Layar Penuh (Fullscreen)';
      setTimeout(() => applyPreviewZoom(state.previewZoom), 50);
    });

    window.addEventListener('resize', () => {
      if (state.previewZoom > 1 || document.fullscreenElement === canvasStage) {
        applyPreviewZoom(state.previewZoom);
      }
    });

    // Pan preview saat mode zoom: Ctrl + klik tahan geser (atau klik tengah tahan geser)
    const panState = {
      active: false,
      middleDrag: false,
      lastX: null,
      lastY: null,
      hovering: false,
    };

    function resetPanState() {
      panState.active = false;
      panState.middleDrag = false;
      panState.lastX = null;
      panState.lastY = null;
      if (!dragState.mode) {
        canvasViewport.style.cursor = '';
        canvas.style.cursor = 'default';
      }
    }

    canvasViewport.addEventListener('pointerenter', () => {
      panState.hovering = true;
    });

    canvasViewport.addEventListener('pointerleave', () => {
      panState.hovering = false;
      if (!panState.active) resetPanState();
    });

    canvasViewport.addEventListener('pointerdown', (e) => {
      if (state.isRendering || state.previewZoom <= 1) return;
      if ((e.ctrlKey && e.button === 0) || e.button === 1) {
        e.preventDefault();
        panState.active = true;
        panState.middleDrag = e.button === 1;
        panState.lastX = e.clientX;
        panState.lastY = e.clientY;
        canvasViewport.style.cursor = 'grabbing';
        canvas.style.cursor = 'grabbing';
        try { canvasViewport.setPointerCapture(e.pointerId); } catch (_) {}
      }
    });

    canvasViewport.addEventListener('pointermove', (e) => {
      if (state.isRendering || state.previewZoom <= 1 || dragState.mode) return;

      if (panState.active) {
        if (panState.lastX !== null && panState.lastY !== null) {
          const dx = e.clientX - panState.lastX;
          const dy = e.clientY - panState.lastY;
          canvasViewport.scrollLeft -= dx;
          canvasViewport.scrollTop -= dy;
        }
        panState.lastX = e.clientX;
        panState.lastY = e.clientY;
        canvasViewport.style.cursor = 'grabbing';
        canvas.style.cursor = 'grabbing';
      }
    });

    function endViewportPan(e) {
      if (panState.active) {
        try { canvasViewport.releasePointerCapture(e.pointerId); } catch (_) {}
        resetPanState();
      }
    }
    canvasViewport.addEventListener('pointerup', endViewportPan);
    canvasViewport.addEventListener('pointercancel', endViewportPan);

    window.addEventListener('keyup', (e) => {
      if (e.key === 'Control' && !panState.middleDrag) {
        resetPanState();
      }
    });

    window.addEventListener('blur', resetPanState);

    // Re-apply zoom when aspect ratio changes
    const _origApplyRes = applyCanvasResolution;
    applyCanvasResolution = function() {
      _origApplyRes();
      applyPreviewZoom(state.previewZoom);
    };

    /* ========================================================================
       6. TEMPLATE / PRESET MANAGER (LOCALSTORAGE + JSON EXPORT/IMPORT)
       ======================================================================== */
    const PRESETS_STORAGE_KEY = 'kumori_visualizer_presets_v1';

    const BUILTIN_PRESETS = {
      'Kumori Classic (Warm)': {
        version: 1,
        style: 'bars',
        ratio: '16:9',
        resolution: 1080,
        fps: 30,
        videoBitrate: 8_000_000,
        audioBitrate: 192_000,
        darkCanvas: false,
        bgColor: '#F7F6F2',
        bgBlur: 0,
        bgDim: 30,
        sensitivity: 1.0,
        smoothing: 0.80,
        minFreq: 40,
        maxFreq: 8000,
        eqBands: [1.0, 1.0, 1.0, 1.0, 1.0],
        waveWidth: 64,
        waveThickness: 1.0,
        customColors: {
          title: null, artist: null, tag: null, visualizer: null, progress: null, logo: null,
          motif1: null, motif2: null, motif3: null, motif4: null,
        },
        layout: {
          logo:       { x: 0.5,  y: 0.25, scale: 0.95 },
          title:      { x: 0.5,  y: 0.43, scale: 1.0 },
          tag:        { x: 0.5,  y: 0.90, scale: 1.0 },
          visualizer: { x: 0.5,  y: 0.64, scale: 1.0 },
          progress:   { x: 0.5,  y: 0.81, scale: 1.0 },
          motif1:     { x: 0.11, y: 0.20, scale: 1.0 },
          motif2:     { x: 0.10, y: 0.78, scale: 1.0 },
          motif3:     { x: 0.89, y: 0.24, scale: 1.0 },
          motif4:     { x: 0.90, y: 0.80, scale: 1.0 },
        },
        visible: {
          logo: true, title: true, tag: true, visualizer: true, progress: true,
          motif1: true, motif2: true, motif3: true, motif4: true,
        },
      },

      'Midnight Rain (Lo-Fi Wave)': {
        version: 1,
        style: 'wave',
        ratio: '16:9',
        resolution: 1080,
        fps: 30,
        videoBitrate: 8_000_000,
        audioBitrate: 192_000,
        darkCanvas: true,
        bgColor: '#131722',
        bgBlur: 0,
        bgDim: 30,
        sensitivity: 1.2,
        smoothing: 0.86,
        minFreq: 30,
        maxFreq: 6000,
        eqBands: [1.5, 1.3, 0.95, 0.8, 0.6],
        waveWidth: 74,
        waveThickness: 1.2,
        customColors: {
          title: '#E8EEF7', artist: '#7AA2F7', tag: '#6B7C99', visualizer: '#7AA2F7', progress: '#9ECE6A', logo: '#E8EEF7',
          motif1: '#3B4A6B', motif2: '#7AA2F7', motif3: '#3B4A6B', motif4: '#7AA2F7',
        },
        layout: {
          logo:       { x: 0.5,  y: 0.24, scale: 0.9 },
          title:      { x: 0.5,  y: 0.42, scale: 1.05 },
          tag:        { x: 0.5,  y: 0.91, scale: 0.95 },
          visualizer: { x: 0.5,  y: 0.65, scale: 1.1 },
          progress:   { x: 0.5,  y: 0.83, scale: 1.0 },
          motif1:     { x: 0.12, y: 0.22, scale: 1.1 },
          motif2:     { x: 0.12, y: 0.78, scale: 0.9 },
          motif3:     { x: 0.88, y: 0.22, scale: 0.9 },
          motif4:     { x: 0.88, y: 0.78, scale: 1.1 },
        },
        visible: {
          logo: true, title: true, tag: true, visualizer: true, progress: true,
          motif1: true, motif2: true, motif3: true, motif4: true,
        },
      },

      'Kyoto Sakura (Orbit Halo)': {
        version: 1,
        style: 'circle',
        ratio: '16:9',
        resolution: 1080,
        fps: 30,
        videoBitrate: 8_000_000,
        audioBitrate: 192_000,
        darkCanvas: false,
        bgColor: '#FAF0F2',
        bgBlur: 0,
        bgDim: 25,
        sensitivity: 1.1,
        smoothing: 0.82,
        minFreq: 60,
        maxFreq: 10000,
        eqBands: [0.85, 1.05, 1.45, 1.3, 1.05],
        waveWidth: 60,
        waveThickness: 1.0,
        customColors: {
          title: '#3A2630', artist: '#C46D85', tag: '#B37B8B', visualizer: '#D4768E', progress: '#3A2630', logo: '#3A2630',
          motif1: '#E5B8C4', motif2: '#D4768E', motif3: '#E5B8C4', motif4: '#D4768E',
        },
        layout: {
          logo:       { x: 0.5,  y: 0.36, scale: 0.95 },
          title:      { x: 0.5,  y: 0.72, scale: 1.0 },
          tag:        { x: 0.5,  y: 0.91, scale: 0.95 },
          visualizer: { x: 0.5,  y: 0.36, scale: 1.05 },
          progress:   { x: 0.5,  y: 0.84, scale: 0.95 },
          motif1:     { x: 0.14, y: 0.36, scale: 1.0 },
          motif2:     { x: 0.14, y: 0.72, scale: 0.85 },
          motif3:     { x: 0.86, y: 0.36, scale: 1.0 },
          motif4:     { x: 0.86, y: 0.72, scale: 0.85 },
        },
        visible: {
          logo: true, title: true, tag: true, visualizer: true, progress: true,
          motif1: true, motif2: false, motif3: true, motif4: false,
        },
      },
    };

    const presetNameInput = document.getElementById('presetNameInput');
    const presetDropdownWrap = document.getElementById('presetDropdownWrap');
    const presetTriggerBtn = document.getElementById('presetTriggerBtn');
    const presetTriggerLabel = document.getElementById('presetTriggerLabel');
    const presetTriggerSwatch = document.getElementById('presetTriggerSwatch');
    const presetTriggerChevron = document.getElementById('presetTriggerChevron');
    const presetMenuPanel = document.getElementById('presetMenuPanel');
    const presetImportInput = document.getElementById('presetImportInput');
    let selectedPresetVal = '';
    let presetMenuOpen = false;

    function getSavedPresets() {
      try {
        const raw = localStorage.getItem(PRESETS_STORAGE_KEY);
        const parsed = raw ? JSON.parse(raw) : {};
        return (parsed && typeof parsed === 'object') ? parsed : {};
      } catch (_) {
        return {};
      }
    }

    function setSavedPresets(obj) {
      try {
        localStorage.setItem(PRESETS_STORAGE_KEY, JSON.stringify(obj));
      } catch (err) {
        console.error('Gagal menyimpan preset:', err);
      }
    }

    function captureCurrentPreset() {
      return {
        version: 1,
        style: state.style,
        ratio: state.ratio,
        resolution: state.resolution,
        fps: state.fps,
        videoBitrate: state.videoBitrate,
        audioBitrate: state.audioBitrate,
        darkCanvas: state.darkCanvas,
        showFrame: state.showFrame,
        bgColor: state.bgColor,
        bgBlur: state.bgBlur,
        bgDim: state.bgDim,
        sensitivity: state.sensitivity,
        smoothing: state.smoothing,
        minFreq: state.minFreq,
        maxFreq: state.maxFreq,
        eqBands: [...state.eqBands],
        waveWidth: state.waveWidth,
        waveThickness: state.waveThickness,
        songTitle: state.songTitle,
        artistName: state.artistName,
        handle: state.handle,
        fontFamily: state.fontFamily,
        textBold: state.textBold,
        textItalic: state.textItalic,
        textStroke: state.textStroke,
        textStrokeColor: state.textStrokeColor,
        textSpacing: state.textSpacing,
        fxGlow: state.fxGlow,
        fxShadow: state.fxShadow,
        fxPower: state.fxPower,
        fxGlowColor: state.fxGlowColor,
        customColors: { ...state.customColors },
        layout: JSON.parse(JSON.stringify(state.layout)),
        visible: { ...state.visible },
        introEnabled: state.introEnabled,
        introDuration: state.introDuration,
        outroEnabled: state.outroEnabled,
        outroDuration: state.outroDuration,
        introOutroBlur: state.introOutroBlur,
        introOutroArtistText: state.introOutroArtistText,
      };
    }

    function applyPresetData(data, label = 'Preset') {
      if (!data || typeof data !== 'object') return;

      // Style, Ratio, Resolution, FPS, Bitrates
      if (data.style) state.style = data.style;
      if (data.ratio) state.ratio = data.ratio;
      if (data.resolution) state.resolution = Number(data.resolution) || 1080;
      if (data.fps) state.fps = Math.min(60, Number(data.fps) || 30);
      if (data.videoBitrate) state.videoBitrate = Number(data.videoBitrate) || 8_000_000;
      if (data.audioBitrate) state.audioBitrate = Number(data.audioBitrate) || 192_000;

      // Canvas & Background
      if (typeof data.darkCanvas === 'boolean') state.darkCanvas = data.darkCanvas;
      if (typeof data.showFrame === 'boolean') { state.showFrame = data.showFrame; const vf = document.getElementById('visFrameToggle'); if (vf) vf.classList.toggle('active', state.showFrame); }
      if (data.bgColor) state.bgColor = data.bgColor;
      if (typeof data.bgBlur === 'number') state.bgBlur = data.bgBlur;
      if (typeof data.bgDim === 'number') state.bgDim = data.bgDim;

      // Visual-only preset: keep minFreq, maxFreq, eqBands, smoothing & sensitivity untouched
      if (typeof data.waveWidth === 'number') state.waveWidth = data.waveWidth;
      if (typeof data.waveThickness === 'number') state.waveThickness = data.waveThickness;

      // Texts
      if (typeof data.songTitle === 'string') state.songTitle = data.songTitle;
      if (typeof data.artistName === 'string') state.artistName = data.artistName;
      if (typeof data.handle === 'string') state.handle = data.handle;
      if (typeof data.fontFamily === 'string' && FONT_FAMILIES[data.fontFamily]) { state.fontFamily = data.fontFamily; visFontDropdown.setValue(state.fontFamily); }
      if (typeof data.textBold === 'boolean') state.textBold = data.textBold;
      if (typeof data.textItalic === 'boolean') state.textItalic = data.textItalic;
      if (typeof data.textStroke === 'boolean') state.textStroke = data.textStroke;
      if (typeof data.textStrokeColor === 'string') state.textStrokeColor = data.textStrokeColor;
      if (typeof data.textSpacing === 'number') state.textSpacing = data.textSpacing;
      if (typeof data.fxGlow === 'boolean') state.fxGlow = data.fxGlow;
      if (typeof data.fxShadow === 'boolean') state.fxShadow = data.fxShadow;
      if (typeof data.fxPower === 'number') state.fxPower = data.fxPower;
      if (typeof data.fxGlowColor === 'string') state.fxGlowColor = data.fxGlowColor;
      syncVisTextFxUI();

      // Colors, Layout & Visibility
      if (data.customColors && typeof data.customColors === 'object') {
        Object.keys(state.customColors).forEach((k) => {
          state.customColors[k] = data.customColors[k] || null;
        });
      }
      if (data.layout && typeof data.layout === 'object') {
        Object.keys(state.layout).forEach((k) => {
          if (data.layout[k]) {
            state.layout[k] = {
              x: Number(data.layout[k].x ?? state.layout[k].x),
              y: Number(data.layout[k].y ?? state.layout[k].y),
              scale: Number(data.layout[k].scale ?? state.layout[k].scale),
            };
          }
        });
      }
      if (data.visible && typeof data.visible === 'object') {
        Object.keys(state.visible).forEach((k) => {
          if (typeof data.visible[k] === 'boolean') state.visible[k] = data.visible[k];
        });
      }

      // Sync All UI Controls
      applyCanvasResolution();
      syncForegroundBtn();
      bgColorPicker.value = state.bgColor;
      document.getElementById('bgBlurSlider').value = state.bgBlur;
      document.getElementById('bgBlurVal').textContent = `${state.bgBlur} px`;
      document.getElementById('bgDimSlider').value = state.bgDim;
      document.getElementById('bgDimVal').textContent = `${state.bgDim}%`;

      document.getElementById('songTitleInput').value = state.songTitle;
      document.getElementById('artistInput').value = state.artistName;
      document.getElementById('tagInput').value = state.handle;

      document.querySelectorAll('.style-btn').forEach(b => b.classList.toggle('active', b.dataset.style === state.style));
      document.querySelectorAll('.ratio-btn').forEach(b => b.classList.toggle('active', b.dataset.ratio === state.ratio));
      document.querySelectorAll('.res-btn').forEach(b => b.classList.toggle('active', parseInt(b.dataset.res, 10) === state.resolution));
      document.querySelectorAll('.fps-btn').forEach(b => b.classList.toggle('active', parseInt(b.dataset.fps, 10) === state.fps));
      videoBitrateDropdown.setValue(state.videoBitrate);
      audioBitrateDropdown.setValue(state.audioBitrate);

      document.getElementById('waveWidthSlider').value = state.waveWidth;
      document.getElementById('waveWidthVal').textContent = `${state.waveWidth}%`;
      document.getElementById('waveThickSlider').value = state.waveThickness;
      document.getElementById('waveThickVal').textContent = `${state.waveThickness.toFixed(1)}x`;

      // Sync Color Inputs
      const fallbackColors = {
        title: '#2B303A', artist: '#8DA2B5', tag: '#8DA2B5',
        visualizer: '#2B303A', progress: '#2B303A', logo: '#2B303A',
        motif1: '#8DA2B5', motif2: '#8DA2B5', motif3: '#8DA2B5', motif4: '#8DA2B5',
      };
      COLOR_BINDINGS.forEach(([inputId, key]) => {
        const inp = document.getElementById(inputId);
        if (inp) inp.value = state.customColors[key] || fallbackColors[key];
      });

      syncElementControlUI(state.activeControlEl);
      updateStatus(`Preset diterapkan: ${label}`, '#2B303A');
    }

    function resolvePresetByValue(val) {
      if (!val) return null;
      if (val.startsWith('builtin:')) {
        const name = val.slice('builtin:'.length);
        return BUILTIN_PRESETS[name] ? { name, data: BUILTIN_PRESETS[name], isBuiltin: true } : null;
      }
      if (val.startsWith('user:')) {
        const name = val.slice('user:'.length);
        const presets = getSavedPresets();
        return presets[name] ? { name, data: presets[name], isBuiltin: false } : null;
      }
      return null;
    }

    function setPresetMenuOpen(open) {
      presetMenuOpen = open;
      presetMenuPanel.classList.toggle('is-open', open);
      presetTriggerBtn.setAttribute('aria-expanded', String(open));
      presetTriggerChevron.style.transform = open ? 'rotate(180deg)' : '';
    }

    function syncPresetTrigger() {
      const resolved = resolvePresetByValue(selectedPresetVal);
      if (!resolved) {
        presetTriggerLabel.textContent = '-- Pilih Preset --';
        presetTriggerLabel.classList.add('text-[#8DA2B5]');
        presetTriggerSwatch.classList.add('hidden');
      } else {
        presetTriggerLabel.textContent = resolved.name;
        presetTriggerLabel.classList.remove('text-[#8DA2B5]');
        const bg = resolved.data.bgColor || '#F7F6F2';
        const acc = (resolved.data.customColors && resolved.data.customColors.visualizer) || (resolved.data.darkCanvas ? '#E8ECF2' : '#2B303A');
        presetTriggerSwatch.style.background = `linear-gradient(135deg, ${bg} 50%, ${acc} 50%)`;
        presetTriggerSwatch.classList.remove('hidden');
      }
    }

    function buildPresetMenuItem(val, name, data) {
      const btn = document.createElement('button');
      btn.type = 'button';
      btn.setAttribute('role', 'option');
      const isActive = val === selectedPresetVal;
      btn.setAttribute('aria-selected', String(isActive));
      btn.className = `preset-menu-item w-full px-2.5 py-1.5 rounded-lg text-left text-xs text-[#2B303A] flex items-center justify-between gap-2 cursor-pointer${isActive ? ' active' : ''}`;

      const bg = (data && data.bgColor) || '#F7F6F2';
      const acc = (data && data.customColors && data.customColors.visualizer) || (data && data.darkCanvas ? '#E8ECF2' : '#2B303A');
      const styleTag = data && data.style === 'circle' ? 'Circle' : (data && data.style === 'wave' ? 'Wave' : 'Bars');

      btn.innerHTML = `
        <span class="flex items-center gap-2 min-w-0">
          <span class="w-3 h-3 rounded-full border border-[#8DA2B5]/50 shrink-0" style="background: linear-gradient(135deg, ${bg} 50%, ${acc} 50%);"></span>
          <span class="truncate">${name}</span>
        </span>
        <span class="flex items-center gap-1.5 shrink-0">
          <span class="text-[0.625rem] text-[#8DA2B5] px-1.5 py-0.5 rounded bg-[#EFECE5]/60">${styleTag}</span>
          ${isActive ? '<svg class="w-3.5 h-3.5 text-[#2B303A]" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round"><polyline points="20 6 9 17 4 12"/></svg>' : ''}
        </span>
      `;

      btn.addEventListener('click', () => {
        selectedPresetVal = val;
        refreshPresetDropdown(val);
        applyPresetData(data, name);
        setPresetMenuOpen(false);
      });
      return btn;
    }

    function refreshPresetDropdown(selectedVal = selectedPresetVal) {
      selectedPresetVal = selectedVal || '';
      const presets = getSavedPresets();
      const userNames = Object.keys(presets).sort((a, b) => a.localeCompare(b));
      presetMenuPanel.innerHTML = '';

      // Group 1: Built-in Presets
      const hdrBuiltin = document.createElement('div');
      hdrBuiltin.className = 'px-2.5 pt-1 pb-1 text-[0.625rem] font-semibold uppercase tracking-wider text-[#8DA2B5]';
      hdrBuiltin.textContent = 'Preset Bawaan (3)';
      presetMenuPanel.appendChild(hdrBuiltin);

      Object.keys(BUILTIN_PRESETS).forEach((name) => {
        presetMenuPanel.appendChild(buildPresetMenuItem(`builtin:${name}`, name, BUILTIN_PRESETS[name]));
      });

      // Group 2: User Saved Presets
      if (userNames.length > 0) {
        const divLine = document.createElement('div');
        divLine.className = 'my-1.5 border-t border-[#E5E9EC]';
        presetMenuPanel.appendChild(divLine);

        const hdrUser = document.createElement('div');
        hdrUser.className = 'px-2.5 pt-0.5 pb-1 text-[0.625rem] font-semibold uppercase tracking-wider text-[#8DA2B5]';
        hdrUser.textContent = `Preset Tersimpan (${userNames.length})`;
        presetMenuPanel.appendChild(hdrUser);

        userNames.forEach((name) => {
          presetMenuPanel.appendChild(buildPresetMenuItem(`user:${name}`, name, presets[name]));
        });
      }

      syncPresetTrigger();
    }

    presetTriggerBtn.addEventListener('click', (e) => {
      e.stopPropagation();
      setPresetMenuOpen(!presetMenuOpen);
    });

    document.addEventListener('click', (e) => {
      if (presetMenuOpen && !presetDropdownWrap.contains(e.target)) {
        setPresetMenuOpen(false);
      }
    });

    document.addEventListener('keydown', (e) => {
      if (e.key === 'Escape' && presetMenuOpen) {
        setPresetMenuOpen(false);
      }
    });

    document.getElementById('savePresetBtn').addEventListener('click', () => {
      const selected = resolvePresetByValue(selectedPresetVal);
      const name = (presetNameInput.value || '').trim() || (selected && !selected.isBuiltin ? selected.name : '');
      if (!name) {
        updateStatus('Isi nama preset terlebih dahulu', '#E06C75');
        presetNameInput.focus();
        return;
      }
      const presets = getSavedPresets();
      presets[name] = captureCurrentPreset();
      setSavedPresets(presets);
      refreshPresetDropdown(`user:${name}`);
      presetNameInput.value = '';
      updateStatus(`Preset "${name}" tersimpan`, '#2B303A');
    });

    document.getElementById('loadPresetBtn').addEventListener('click', () => {
      const resolved = resolvePresetByValue(selectedPresetVal);
      if (!resolved) {
        setPresetMenuOpen(true);
        updateStatus('Pilih preset yang ingin dimuat', '#8DA2B5');
        return;
      }
      applyPresetData(resolved.data, resolved.name);
    });

    document.getElementById('deletePresetBtn').addEventListener('click', () => {
      const resolved = resolvePresetByValue(selectedPresetVal);
      if (!resolved) {
        updateStatus('Pilih preset yang ingin dihapus', '#8DA2B5');
        return;
      }
      if (resolved.isBuiltin) {
        updateStatus('Preset bawaan tidak bisa dihapus', '#E06C75');
        return;
      }
      const presets = getSavedPresets();
      delete presets[resolved.name];
      setSavedPresets(presets);
      refreshPresetDropdown('');
      updateStatus(`Preset "${resolved.name}" dihapus`, '#8DA2B5');
    });

    document.getElementById('exportPresetBtn').addEventListener('click', () => {
      const selRes = resolvePresetByValue(selectedPresetVal);
      const name = (presetNameInput.value || (selRes ? selRes.name : '') || 'kumori_preset').trim();
      const safeName = name.replace(/[^a-zA-Z0-9_\-]+/g, '_');
      const payload = { name, ...captureCurrentPreset() };
      const blob = new Blob([JSON.stringify(payload, null, 2)], { type: 'application/json' });
      const url = URL.createObjectURL(blob);
      const a = document.createElement('a');
      a.href = url;
      a.download = `${safeName}.json`;
      document.body.appendChild(a);
      a.click();
      a.remove();
      setTimeout(() => URL.revokeObjectURL(url), 4000);
      updateStatus(`Preset diekspor ke ${safeName}.json`, '#2B303A');
    });

    document.getElementById('importPresetBtn').addEventListener('click', () => {
      presetImportInput.click();
    });

    presetImportInput.addEventListener('change', async (e) => {
      const file = e.target.files[0];
      if (!file) return;
      try {
        const text = await file.text();
        const data = JSON.parse(text);
        const name = (data.name || file.name.replace(/\.json$/i, '')).trim();
        const presets = getSavedPresets();
        presets[name] = data;
        setSavedPresets(presets);
        refreshPresetDropdown(`user:${name}`);
        applyPresetData(data, name);
      } catch (err) {
        console.error(err);
        updateStatus('File preset JSON tidak valid', '#E06C75');
      } finally {
        presetImportInput.value = '';
      }
    });

    refreshPresetDropdown();

    /* ========================================================================
       7. RESIZABLE GUI PANES & CARDS (SPLITTER + PER-CARD HEIGHT + PERSIST)
       ======================================================================== */
    (function setupResizableGUI() {
      const PANE_KEY = 'kumori_gui_sizes_v1';
      const studioMain = document.getElementById('studioMain');
      const colResizer = document.getElementById('colResizer');
      const stageResizer = document.getElementById('stageResizer');
      const rightPane = document.getElementById('rightStudioPane');

      let saved = {};
      try {
        saved = JSON.parse(localStorage.getItem(PANE_KEY) || '{}') || {};
      } catch (_) { saved = {}; }

      function persistSizes() {
        try { localStorage.setItem(PANE_KEY, JSON.stringify(saved)); } catch (_) {}
      }

      // Apply saved sidebar width
      function applySidebarWidth(px) {
        if (!px) {
          document.documentElement.style.removeProperty('--sidebar-w');
          delete saved.sidebarW;
        } else {
          const maxW = Math.min(720, Math.round(window.innerWidth * 0.55));
          const clamped = Math.max(280, Math.min(maxW, Math.round(px)));
          document.documentElement.style.setProperty('--sidebar-w', `${clamped}px`);
          saved.sidebarW = clamped;
        }
        persistSizes();
        applyPreviewZoom(state.previewZoom);
      }

      // Apply saved preview stage height
      function applyStageHeight(px) {
        if (!px) {
          state.customStageH = null;
          canvasStage.style.height = '';
          canvasViewport.style.maxHeight = '';
          delete saved.stageH;
        } else {
          const maxH = Math.round(window.innerHeight * 0.86);
          const clamped = Math.max(220, Math.min(maxH, Math.round(px)));
          state.customStageH = clamped;
          canvasStage.style.height = `${clamped}px`;
          canvasViewport.style.maxHeight = `${Math.max(160, clamped - 60)}px`;
          saved.stageH = clamped;
        }
        persistSizes();
        applyPreviewZoom(state.previewZoom);
      }

      if (saved.sidebarW) applySidebarWidth(saved.sidebarW);
      if (saved.stageH) applyStageHeight(saved.stageH);

      // 1) Main Vertical Column Resizer (Left Preview <-> Right Controls)
      if (colResizer && rightPane) {
        let draggingCol = false;
        let startX = 0;
        let startW = 390;

        colResizer.addEventListener('pointerdown', (e) => {
          if (e.button !== 0) return;
          e.preventDefault();
          draggingCol = true;
          startX = e.clientX;
          startW = rightPane.getBoundingClientRect().width;
          colResizer.classList.add('is-dragging');
          document.body.classList.add('is-resizing-gui');
          document.body.style.cursor = 'col-resize';
          try { colResizer.setPointerCapture(e.pointerId); } catch (_) {}
        });

        colResizer.addEventListener('pointermove', (e) => {
          if (!draggingCol) return;
          const dx = startX - e.clientX; // dragging left widens right sidebar
          applySidebarWidth(startW + dx);
        });

        function endColDrag(e) {
          if (!draggingCol) return;
          draggingCol = false;
          colResizer.classList.remove('is-dragging');
          document.body.classList.remove('is-resizing-gui');
          document.body.style.cursor = '';
          try { colResizer.releasePointerCapture(e.pointerId); } catch (_) {}
        }
        colResizer.addEventListener('pointerup', endColDrag);
        colResizer.addEventListener('pointercancel', endColDrag);
        colResizer.addEventListener('dblclick', () => {
          applySidebarWidth(null);
          updateStatus('Lebar panel direset ke default', '#8DA2B5');
        });
      }

      // 2) Preview Stage Horizontal Resizer (Up / Down)
      if (stageResizer) {
        let draggingStage = false;
        let startY = 0;
        let startH = 0;

        stageResizer.addEventListener('pointerdown', (e) => {
          if (e.button !== 0) return;
          e.preventDefault();
          draggingStage = true;
          startY = e.clientY;
          startH = canvasStage.getBoundingClientRect().height;
          stageResizer.classList.add('is-dragging');
          document.body.classList.add('is-resizing-gui');
          document.body.style.cursor = 'row-resize';
          try { stageResizer.setPointerCapture(e.pointerId); } catch (_) {}
        });

        stageResizer.addEventListener('pointermove', (e) => {
          if (!draggingStage) return;
          applyStageHeight(startH + (e.clientY - startY));
        });

        function endStageDrag(e) {
          if (!draggingStage) return;
          draggingStage = false;
          stageResizer.classList.remove('is-dragging');
          document.body.classList.remove('is-resizing-gui');
          document.body.style.cursor = '';
          try { stageResizer.releasePointerCapture(e.pointerId); } catch (_) {}
        }
        stageResizer.addEventListener('pointerup', endStageDrag);
        stageResizer.addEventListener('pointercancel', endStageDrag);
        stageResizer.addEventListener('dblclick', () => {
          applyStageHeight(null);
          updateStatus('Tinggi preview direset ke default', '#8DA2B5');
        });
      }

    })();

    /* ========================================================================
       8. MULTI-LANGUAGE ENGINE (ID / EN / JP)
       ======================================================================== */
    const I18N = {
      id: {
        status_ready: 'Siap — unggah file audio',
        no_file: 'Belum ada file',
        light_menu: 'Light Menu',
        dark_menu: 'Dark Menu',
        render_title: 'Merender Video MP4',
        render_cancel: 'Batalkan Render',
        canvas_hint: 'Scroll zoom • Ctrl + geser pan • Klik elemen geser / resize',
        loop_btn: 'Loop',
        preset_title: 'Template / Preset',
        export_json: 'Export JSON',
        import_json: 'Import JSON',
        preset_select_placeholder: '-- Pilih Preset --',
        preset_group_builtin: 'Preset Bawaan (3)',
        preset_group_user: 'Preset Tersimpan',
        btn_load: 'Muat',
        btn_delete: 'Hapus',
        btn_save: 'Simpan',
        preset_placeholder: 'Nama preset baru (mis. Lo-Fi Dark)...',
        card1_title: '1. Audio & Logo',
        drop_audio_title: 'Klik atau tarik file audio ke sini',
        btn_upload_logo: 'Unggah Logo PNG (Opsional)',
        btn_reset: 'Reset',
        card_bg_title: '2. Background & Tema',
        card_text_title: '3. Teks, Font & Efek',
        card_layout_title: '4. Gaya Visualizer & Tata Letak',
        card_colors_title: '5. Warna Teks & Elemen',
        ink_dark: 'Teks & Ikon: Gelap',
        ink_light: 'Teks & Ikon: Terang',
        bg_canvas: 'Background Kanvas',
        btn_upload_bg: 'Unggah Gambar Background',
        bg_blur: 'Blur Gambar',
        bg_dim: 'Redupkan (Overlay)',
        label_song_title: 'Judul Lagu',
        label_artist: 'Channel / Artis',
        label_tag: 'Tag / Handle',
        label_vis_style: 'Gaya Visualizer',
        style_bars: 'Garis Spektrum',
        style_wave: 'Gelombang',
        style_circle: 'Lingkaran',
        layout_section: 'Tata Letak, Ukuran & Visibilitas',
        hide_motifs: 'Hide Hiasan',
        show_motifs: 'Show Hiasan',
        pill_logo: 'Logo',
        pill_title: 'Judul',
        pill_tag: 'Tag',
        pill_wave: 'Wave',
        pill_bar: 'Bar',
        pill_motif1: 'Hiasan 1',
        pill_motif2: 'Hiasan 2',
        pill_motif3: 'Hiasan 3',
        pill_motif4: 'Hiasan 4',
        el_logo: 'Logo',
        el_title: 'Judul & Artis',
        el_tag: 'Tag',
        el_visualizer: 'Waveform',
        el_progress: 'Progress Bar',
        el_motif1: 'Hiasan 1',
        el_motif2: 'Hiasan 2',
        el_motif3: 'Hiasan 3',
        el_motif4: 'Hiasan 4',
        label_size: 'Ukuran',
        vis_shown: 'Tampil',
        vis_hidden: 'Disembunyikan',
        label_wave_width: 'Lebar Wave / Bar',
        label_wave_thick: 'Ketebalan Garis',
        label_colors: 'Warna Teks & Elemen',
        btn_reset_colors: 'Reset Warna',
        color_title: 'Judul',
        color_artist: 'Artis',
        color_tag: 'Tag',
        color_wave: 'Wave',
        color_bar: 'Bar',
        color_logo: 'Logo',
        card3_title: '7. Frekuensi & Smoothing',
        freq_vocal: 'Vokal & Mid (250–4k)',
        label_min_freq: 'Min Frekuensi',
        label_max_freq: 'Max Frekuensi',
        label_eq: 'Equalizer Waveform (5-Band EQ)',
        btn_eq_reset: 'Flat (Reset)',
        eq_vocal: 'Vokal',
        label_smoothing: 'Smoothing (Kehalusan)',
        smooth_sharp: 'Tajam',
        smooth_calm: 'Tenang / Halus',
        label_sensitivity: 'Sensitivitas (Gain)',
        card4_title: '8. Render & Export MP4',
        label_format_res: 'Format & Resolusi',
        label_fps: 'Frame Rate (Mentok 60 FPS)',
        label_video_br: 'Bitrate Video',
        label_audio_br: 'Bitrate Audio',
        btn_render: 'Render & Export MP4',
        render_desc: 'Merender langsung per frame (offline) ke file .MP4 lengkap dengan audio, tanpa perlu merekam layar secara real-time.',
        vbr_4: '4 Mbps (Hemat)',
        vbr_8: '8 Mbps (FHD Standar)',
        vbr_15: '15 Mbps (Tinggi)',
        vbr_25: '25 Mbps (4K Ultra)',
        vbr_40: '40 Mbps (4K Master)',
        abr_128: '128 kbps (AAC)',
        abr_192: '192 kbps (Standar)',
        abr_256: '256 kbps (Tinggi)',
        abr_320: '320 kbps (Studio)',
        status_lang_changed: 'Bahasa diubah ke Indonesia',
        io_card_title: '6. Intro & Outro',
        io_prev_auto: 'Auto',
        io_prev_intro: 'Intro',
        io_prev_outro: 'Outro',
        io_intro_lbl: 'Intro',
        io_outro_lbl: 'Outro',
        io_blur_lbl: 'Blur Video Utama',
        io_upload_logo: 'Logo Intro/Outro (Opsional)',
        io_artist_lbl: 'Teks Nama Artis (Intro/Outro)',
        io_artist_placeholder: 'Kosongkan untuk ikut nama artis utama...',
        io_status_logo_ok: 'Logo Intro/Outro kustom diterapkan',
        io_status_logo_reset: 'Logo Intro/Outro kembali ke logo utama',
        label_render_range: 'Rentang Render',
        label_render_start: 'Mulai (MM:SS)',
        label_render_end: 'Selesai (MM:SS)',
        render_end_placeholder: 'Akhir',
        render_range_full: 'Full',
        btn_set_now: 'Set',
        tab_visualizer: 'Visualizer Studio',
        tab_cover: 'Cover Art Studio',
        cover_hint: 'Klik & geser elemen di kanvas • Tarik titik sudut untuk resize',
        cover_card1: '1. Format & Background',
        cover_ratio_thumb: '16:9 Thumbnail',
        cover_ratio_album: '1:1 Album',
        cover_ratio_vert: '9:16 Vertikal',
        cover_toggle_frame: 'Bingkai Editorial',
        cover_toggle_vignette: 'Vignette Halus',
        cover_card2: '2. Logo, Teks & Efek',
        cover_card_layout: '3. Tata Letak & Ukuran',
        cover_label_badge: 'Badge / Tag',
        cover_pill_motif: 'Hiasan',
        cover_card3: '4. Warna & Export',
        cover_color_frame: 'Bingkai & Hiasan',
        cover_export_png: 'Export PNG',
        cover_export_jpg: 'Export JPG',
        cover_exported: 'Cover art berhasil diunduh',
        cover_custom_res: 'Resolusi / Kualitas',
        cover_mock_title: 'Preview Platform',
        label_font: 'Font Teks',
        label_text_fx: 'Gaya Teks & Efek Aset',
        fx_stroke: 'Stroke',
        fx_glow: 'Glow',
        fx_shadow: 'Shadow',
        label_spacing: 'Spasi Teks',
        label_fx_power: 'Intensitas FX',
      },
      en: {
        status_ready: 'Ready — upload an audio file',
        no_file: 'No file loaded',
        light_menu: 'Light Menu',
        dark_menu: 'Dark Menu',
        render_title: 'Rendering MP4 Video',
        render_cancel: 'Cancel Render',
        canvas_hint: 'Scroll to zoom • Ctrl + drag to pan • Click element to move / resize',
        loop_btn: 'Loop',
        preset_title: 'Template / Preset',
        export_json: 'Export JSON',
        import_json: 'Import JSON',
        preset_select_placeholder: '-- Select Preset --',
        preset_group_builtin: 'Built-in Presets (3)',
        preset_group_user: 'Saved Presets',
        btn_load: 'Load',
        btn_delete: 'Delete',
        btn_save: 'Save',
        preset_placeholder: 'New preset name (e.g. Lo-Fi Dark)...',
        card1_title: '1. Audio & Logo',
        drop_audio_title: 'Click or drop an audio file here',
        btn_upload_logo: 'Upload PNG Logo (Optional)',
        btn_reset: 'Reset',
        card_bg_title: '2. Background & Theme',
        card_text_title: '3. Text, Font & FX',
        card_layout_title: '4. Visualizer Style & Layout',
        card_colors_title: '5. Text & Element Colors',
        ink_dark: 'Text & Icons: Dark',
        ink_light: 'Text & Icons: Light',
        bg_canvas: 'Canvas Background',
        btn_upload_bg: 'Upload Background Image',
        bg_blur: 'Image Blur',
        bg_dim: 'Dim Overlay',
        label_song_title: 'Song Title',
        label_artist: 'Channel / Artist',
        label_tag: 'Tag / Handle',
        label_vis_style: 'Visualizer Style',
        style_bars: 'Spectrum Bars',
        style_wave: 'Waveform',
        style_circle: 'Circular',
        layout_section: 'Layout, Scale & Visibility',
        hide_motifs: 'Hide Motifs',
        show_motifs: 'Show Motifs',
        pill_logo: 'Logo',
        pill_title: 'Title',
        pill_tag: 'Tag',
        pill_wave: 'Wave',
        pill_bar: 'Bar',
        pill_motif1: 'Motif 1',
        pill_motif2: 'Motif 2',
        pill_motif3: 'Motif 3',
        pill_motif4: 'Motif 4',
        el_logo: 'Logo',
        el_title: 'Title & Artist',
        el_tag: 'Tag',
        el_visualizer: 'Waveform',
        el_progress: 'Progress Bar',
        el_motif1: 'Motif 1',
        el_motif2: 'Motif 2',
        el_motif3: 'Motif 3',
        el_motif4: 'Motif 4',
        label_size: 'Scale',
        vis_shown: 'Visible',
        vis_hidden: 'Hidden',
        label_wave_width: 'Wave / Bar Width',
        label_wave_thick: 'Line Thickness',
        label_colors: 'Text & Element Colors',
        btn_reset_colors: 'Reset Colors',
        color_title: 'Title',
        color_artist: 'Artist',
        color_tag: 'Tag',
        color_wave: 'Wave',
        color_bar: 'Bar',
        color_logo: 'Logo',
        card3_title: '7. Frequency & Smoothing',
        freq_vocal: 'Vocal & Mid (250–4k)',
        label_min_freq: 'Min Frequency',
        label_max_freq: 'Max Frequency',
        label_eq: 'Waveform Equalizer (5-Band EQ)',
        btn_eq_reset: 'Flat (Reset)',
        eq_vocal: 'Vocal',
        label_smoothing: 'Smoothing',
        smooth_sharp: 'Sharp',
        smooth_calm: 'Smooth / Calm',
        label_sensitivity: 'Sensitivity (Gain)',
        card4_title: '8. Render & Export MP4',
        label_format_res: 'Format & Resolution',
        label_fps: 'Frame Rate (Max 60 FPS)',
        label_video_br: 'Video Bitrate',
        label_audio_br: 'Audio Bitrate',
        btn_render: 'Render & Export MP4',
        render_desc: 'Renders directly frame-by-frame (offline) into an .MP4 file with audio, without real-time screen recording.',
        vbr_4: '4 Mbps (Compact)',
        vbr_8: '8 Mbps (FHD Standard)',
        vbr_15: '15 Mbps (High)',
        vbr_25: '25 Mbps (4K Ultra)',
        vbr_40: '40 Mbps (4K Master)',
        abr_128: '128 kbps (AAC)',
        abr_192: '192 kbps (Standard)',
        abr_256: '256 kbps (High)',
        abr_320: '320 kbps (Studio)',
        status_lang_changed: 'Language switched to English',
        io_card_title: '6. Intro & Outro',
        io_prev_auto: 'Auto',
        io_prev_intro: 'Intro',
        io_prev_outro: 'Outro',
        io_intro_lbl: 'Intro',
        io_outro_lbl: 'Outro',
        io_blur_lbl: 'Main Video Blur',
        io_upload_logo: 'Intro/Outro Logo (Optional)',
        io_artist_lbl: 'Artist Name Text (Intro/Outro)',
        io_artist_placeholder: 'Leave blank to use main artist name...',
        io_status_logo_ok: 'Custom Intro/Outro logo applied',
        io_status_logo_reset: 'Intro/Outro logo reset to main logo',
        label_render_range: 'Render Range',
        label_render_start: 'Start (MM:SS)',
        label_render_end: 'Finish (MM:SS)',
        render_end_placeholder: 'End',
        render_range_full: 'Full',
        btn_set_now: 'Set',
        tab_visualizer: 'Visualizer Studio',
        tab_cover: 'Cover Art Studio',
        cover_hint: 'Click & drag elements on canvas • Drag corner dot to resize',
        cover_card1: '1. Format & Background',
        cover_ratio_thumb: '16:9 Thumbnail',
        cover_ratio_album: '1:1 Album',
        cover_ratio_vert: '9:16 Vertical',
        cover_toggle_frame: 'Editorial Frame',
        cover_toggle_vignette: 'Subtle Vignette',
        cover_card2: '2. Logo, Text & FX',
        cover_card_layout: '3. Layout & Scale',
        cover_label_badge: 'Badge / Tag',
        cover_pill_motif: 'Motif',
        cover_card3: '4. Colors & Export',
        cover_color_frame: 'Frame & Motif',
        cover_export_png: 'Export PNG',
        cover_export_jpg: 'Export JPG',
        cover_exported: 'Cover art downloaded',
        cover_custom_res: 'Resolution / Quality',
        cover_mock_title: 'Platform Preview',
        label_font: 'Text Font',
        label_text_fx: 'Text Style & Asset FX',
        fx_stroke: 'Stroke',
        fx_glow: 'Glow',
        fx_shadow: 'Shadow',
        label_spacing: 'Letter Spacing',
        label_fx_power: 'FX Intensity',
      },
      jp: {
        status_ready: '準備完了 — 音声ファイルをアップロード',
        no_file: 'ファイル未選択',
        light_menu: 'ライトUI',
        dark_menu: 'ダークUI',
        render_title: 'MP4動画をレンダリング中',
        render_cancel: 'レンダリングを中止',
        canvas_hint: 'スクロールで拡大縮小 • Ctrl+ドラッグで移動 • 要素クリックで位置・サイズ変更',
        loop_btn: 'ループ',
        preset_title: 'テンプレート / プリセット',
        export_json: 'JSON書出',
        import_json: 'JSON読込',
        preset_select_placeholder: '-- プリセットを選択 --',
        preset_group_builtin: '標準プリセット (3)',
        preset_group_user: '保存済みプリセット',
        btn_load: '適用',
        btn_delete: '削除',
        btn_save: '保存',
        preset_placeholder: '新しいプリセット名 (例: Lo-Fi Dark)...',
        card1_title: '1. オーディオ & ロゴ',
        drop_audio_title: 'クリックまたは音声ファイルをドロップ',
        btn_upload_logo: 'PNGロゴをアップロード (任意)',
        btn_reset: 'リセット',
        card_bg_title: '2. 背景 & テーマ',
        card_text_title: '3. テキスト・フォント・効果',
        card_layout_title: '4. スタイル & レイアウト',
        card_colors_title: '5. テキスト & 要素カラー',
        ink_dark: '文字・アイコン: ダーク',
        ink_light: '文字・アイコン: ライト',
        bg_canvas: 'キャンバス背景',
        btn_upload_bg: '背景画像をアップロード',
        bg_blur: '背景ぼかし',
        bg_dim: '暗さ (オーバーレイ)',
        label_song_title: '曲名',
        label_artist: 'チャンネル / アーティスト',
        label_tag: 'タグ / ハンドル',
        label_vis_style: 'ビジュアライザースタイル',
        style_bars: 'スペクトラム',
        style_wave: 'ウェーブ',
        style_circle: 'サークル',
        layout_section: 'レイアウト・サイズ・表示',
        hide_motifs: '装飾を隠す',
        show_motifs: '装飾を表示',
        pill_logo: 'ロゴ',
        pill_title: 'タイトル',
        pill_tag: 'タグ',
        pill_wave: '波形',
        pill_bar: 'バー',
        pill_motif1: '装飾 1',
        pill_motif2: '装飾 2',
        pill_motif3: '装飾 3',
        pill_motif4: '装飾 4',
        el_logo: 'ロゴ',
        el_title: 'タイトル & アーティスト',
        el_tag: 'タグ',
        el_visualizer: 'ウェーブフォーム',
        el_progress: '再生バー',
        el_motif1: '装飾 1',
        el_motif2: '装飾 2',
        el_motif3: '装飾 3',
        el_motif4: '装飾 4',
        label_size: 'サイズ',
        vis_shown: '表示中',
        vis_hidden: '非表示',
        label_wave_width: '波形・バー幅',
        label_wave_thick: '線の太さ',
        label_colors: 'テキスト & 要素の色',
        btn_reset_colors: '色をリセット',
        color_title: 'タイトル',
        color_artist: '作者',
        color_tag: 'タグ',
        color_wave: '波形',
        color_bar: 'バー',
        color_logo: 'ロゴ',
        card3_title: '7. 周波数 & スムージング',
        freq_vocal: 'ボーカル & 中域 (250–4k)',
        label_min_freq: '最小周波数',
        label_max_freq: '最大周波数',
        label_eq: '波形イコライザー (5-Band EQ)',
        btn_eq_reset: 'フラット (リセット)',
        eq_vocal: 'ボーカル',
        label_smoothing: 'スムージング (滑らかさ)',
        smooth_sharp: 'シャープ',
        smooth_calm: '滑らか',
        label_sensitivity: '感度 (ゲイン)',
        card4_title: '8. MP4レンダリング & 書き出し',
        label_format_res: 'フォーマット & 解像度',
        label_fps: 'フレームレート (最大60 FPS)',
        label_video_br: '映像ビットレート',
        label_audio_br: '音声ビットレート',
        btn_render: 'MP4をレンダリング & 書き出し',
        render_desc: 'リアルタイム録画なしで、音声付き.MP4をフレーム単位で直接オフライン書き出しします。',
        vbr_4: '4 Mbps (軽量)',
        vbr_8: '8 Mbps (FHD標準)',
        vbr_15: '15 Mbps (高画質)',
        vbr_25: '25 Mbps (4K Ultra)',
        vbr_40: '40 Mbps (4K Master)',
        abr_128: '128 kbps (AAC)',
        abr_192: '192 kbps (標準)',
        abr_256: '256 kbps (高音質)',
        abr_320: '320 kbps (スタジオ)',
        status_lang_changed: '言語を日本語に切り替えました',
        io_card_title: '6. イントロ & アウトロ',
        io_prev_auto: '自動',
        io_prev_intro: 'イントロ',
        io_prev_outro: 'アウトロ',
        io_intro_lbl: 'イントロ',
        io_outro_lbl: 'アウトロ',
        io_blur_lbl: '背景動画ブラー',
        io_upload_logo: '専用ロゴ画像 (任意)',
        io_artist_lbl: 'アーティスト名テキスト (任意)',
        io_artist_placeholder: '空欄の場合はメインのアーティスト名を使用...',
        io_status_logo_ok: 'イントロ/アウトロ用ロゴを適用しました',
        io_status_logo_reset: 'イントロ/アウトロ用ロゴをリセットしました',
        label_render_range: 'レンダリング範囲',
        label_render_start: '開始 (MM:SS)',
        label_render_end: '終了 (MM:SS)',
        render_end_placeholder: '最後',
        render_range_full: '全編',
        btn_set_now: '現在位置',
        tab_visualizer: 'Visualizer Studio',
        tab_cover: 'Cover Art Studio',
        cover_hint: '要素をドラッグして移動 • 右下の丸をドラッグでリサイズ',
        cover_card1: '1. フォーマット & 背景',
        cover_ratio_thumb: '16:9 サムネ',
        cover_ratio_album: '1:1 アルバム',
        cover_ratio_vert: '9:16 縦長',
        cover_toggle_frame: 'エディトリアル枠',
        cover_toggle_vignette: 'ビネット効果',
        cover_card2: '2. ロゴ・テキスト・効果',
        cover_card_layout: '3. レイアウト & サイズ',
        cover_label_badge: 'バッジ / タグ',
        cover_pill_motif: '装飾',
        cover_card3: '4. カラー & 書き出し',
        cover_color_frame: '枠 & 装飾',
        cover_export_png: 'PNG書出',
        cover_export_jpg: 'JPG書出',
        cover_exported: 'カバーアートを保存しました',
        cover_custom_res: '解像度 / 品質',
        cover_mock_title: 'プラットフォームプレビュー',
        label_font: 'テキストフォント',
        label_text_fx: '文字スタイル & エフェクト',
        fx_stroke: '縁取り',
        fx_glow: 'グロー',
        fx_shadow: 'シャドウ',
        label_spacing: '文字間隔',
        label_fx_power: '効果の強さ',
      },
    };

    function t(key) {
      const dict = I18N[state.lang] || I18N.id;
      return dict[key] || I18N.id[key] || key;
    }

    const langDropdown = createCustomDropdown({
      wrapId: 'langDropdownWrap',
      triggerId: 'langTriggerBtn',
      labelId: 'langTriggerLabel',
      chevronId: 'langTriggerChevron',
      panelId: 'langMenuPanel',
      initialValue: 'id',
      options: [
        { value: 'id', label: 'Indonesia (ID)', shortLabel: 'ID' },
        { value: 'en', label: 'English (EN)',   shortLabel: 'EN' },
        { value: 'jp', label: '日本語 (JP)',     shortLabel: 'JP' },
      ],
      onSelect: (val) => applyLanguage(val, true),
    });

    function applyLanguage(lang, announce = false) {
      const safeLang = I18N[lang] ? lang : 'id';
      state.lang = safeLang;
      document.documentElement.lang = safeLang === 'jp' ? 'ja' : safeLang;
      langDropdown.setValue(safeLang);
      try { localStorage.setItem('kumori_ui_lang', safeLang); } catch (_) {}

      // 1. Update static data-i18n elements
      document.querySelectorAll('[data-i18n]').forEach((el) => {
        const key = el.dataset.i18n;
        if (key) el.textContent = t(key);
      });
      document.querySelectorAll('[data-i18n-placeholder]').forEach((el) => {
        const key = el.dataset.i18nPlaceholder;
        if (key) el.placeholder = t(key);
      });

      // 2. Update dynamic EL_LABELS
      EL_LABELS.logo = t('el_logo');
      EL_LABELS.title = t('el_title');
      EL_LABELS.tag = t('el_tag');
      EL_LABELS.visualizer = t('el_visualizer');
      EL_LABELS.progress = t('el_progress');
      EL_LABELS.motif1 = t('el_motif1');
      EL_LABELS.motif2 = t('el_motif2');
      EL_LABELS.motif3 = t('el_motif3');
      EL_LABELS.motif4 = t('el_motif4');

      // 3. Update theme toggle, foreground ink button, audio source label, element controls
      uiThemeLabel.textContent = state.uiDark ? t('light_menu') : t('dark_menu');
      darkBtn.textContent = state.darkCanvas ? t('ink_light') : t('ink_dark');
      if (!state.hasAudio) {
        document.getElementById('audioSourceLabel').textContent = t('no_file');
      }
      syncElementControlUI(state.activeControlEl);

      // 4. Update custom dropdown options (Bitrate Video & Audio)
      videoBitrateDropdown.setOptions([
        { value: 4000000,  label: t('vbr_4') },
        { value: 8000000,  label: t('vbr_8') },
        { value: 15000000, label: t('vbr_15') },
        { value: 25000000, label: t('vbr_25') },
        { value: 40000000, label: t('vbr_40') },
      ]);
      audioBitrateDropdown.setOptions([
        { value: 128000, label: t('abr_128') },
        { value: 192000, label: t('abr_192') },
        { value: 256000, label: t('abr_256') },
        { value: 320000, label: t('abr_320') },
      ]);

      // 5. Refresh preset menu headers & trigger placeholder
      refreshPresetDropdown(selectedPresetVal);
      if (typeof window._syncRenderRangeBadge === 'function') window._syncRenderRangeBadge();
      if (typeof window._syncCoverStudioLang === 'function') window._syncCoverStudioLang();
      if (typeof window._syncAppTabIndicator === 'function') window._syncAppTabIndicator();

      if (announce) {
        updateStatus(t('status_lang_changed'), '#2B303A');
      } else if (!state.hasAudio) {
        statusText.textContent = t('status_ready');
      }
    }

    // Hook dynamic UI sync functions to use t()
    const _origSyncForeground = syncForegroundBtn;
    syncForegroundBtn = function() {
      darkBtn.textContent = state.darkCanvas ? t('ink_light') : t('ink_dark');
      darkBtn.classList.toggle('active', state.darkCanvas);
    };

    const _origApplyUITheme = applyUITheme;
    applyUITheme = function(isDark) {
      _origApplyUITheme(isDark);
      uiThemeLabel.textContent = isDark ? t('light_menu') : t('dark_menu');
    };

    const _origSyncMotifBulk = syncMotifBulkBtn;
    syncMotifBulkBtn = function() {
      const anyVisible = ['motif1', 'motif2', 'motif3', 'motif4'].some(k => state.visible[k]);
      toggleAllMotifsBtn.textContent = anyVisible ? t('hide_motifs') : t('show_motifs');
    };

    const _origSyncElUI = syncElementControlUI;
    syncElementControlUI = function(elKey) {
      _origSyncElUI(elKey);
      if (!elKey || !state.layout[elKey]) return;
      const isVis = !!state.visible[elKey];
      toggleElVisLabel.textContent = isVis ? t('vis_shown') : t('vis_hidden');
    };

    const _origSyncPresetTrigger = syncPresetTrigger;
    syncPresetTrigger = function() {
      _origSyncPresetTrigger();
      if (!resolvePresetByValue(selectedPresetVal)) {
        presetTriggerLabel.textContent = t('preset_select_placeholder');
      }
    };

    const _origRefreshPreset = refreshPresetDropdown;
    refreshPresetDropdown = function(selectedVal = selectedPresetVal) {
      _origRefreshPreset(selectedVal);
      const headers = presetMenuPanel.querySelectorAll('div.uppercase');
      if (headers[0]) headers[0].textContent = t('preset_group_builtin');
      if (headers[1]) {
        const userCount = Object.keys(getSavedPresets()).length;
        headers[1].textContent = `${t('preset_group_user')} (${userCount})`;
      }
    };

    // Restore saved language on startup
    try {
      const savedLang = localStorage.getItem('kumori_ui_lang');
      applyLanguage(savedLang || 'id', false);
    } catch (_) {
      applyLanguage('id', false);
    }

    /* ========================================================================
       9. INTRO & OUTRO CONTROLS
       ======================================================================== */
    (function setupIntroOutroControls() {
      const introToggleBtn = document.getElementById('introToggleBtn');
      const outroToggleBtn = document.getElementById('outroToggleBtn');
      const introDurSlider = document.getElementById('introDurSlider');
      const outroDurSlider = document.getElementById('outroDurSlider');
      const introDurVal = document.getElementById('introDurVal');
      const outroDurVal = document.getElementById('outroDurVal');
      const ioBlurSlider = document.getElementById('ioBlurSlider');
      const ioBlurVal = document.getElementById('ioBlurVal');
      const ioLogoInput = document.getElementById('ioLogoInput');
      const uploadIoLogoBtn = document.getElementById('uploadIoLogoBtn');
      const resetIoLogoBtn = document.getElementById('resetIoLogoBtn');
      const ioArtistInput = document.getElementById('ioArtistInput');

      introToggleBtn.addEventListener('click', () => {
        state.introEnabled = !state.introEnabled;
        introToggleBtn.classList.toggle('active', state.introEnabled);
      });

      outroToggleBtn.addEventListener('click', () => {
        state.outroEnabled = !state.outroEnabled;
        outroToggleBtn.classList.toggle('active', state.outroEnabled);
      });

      introDurSlider.addEventListener('input', (e) => {
        state.introDuration = parseFloat(e.target.value);
        introDurVal.textContent = `${state.introDuration.toFixed(1)}s`;
      });

      outroDurSlider.addEventListener('input', (e) => {
        state.outroDuration = parseFloat(e.target.value);
        outroDurVal.textContent = `${state.outroDuration.toFixed(1)}s`;
      });

      ioBlurSlider.addEventListener('input', (e) => {
        state.introOutroBlur = parseInt(e.target.value, 10);
        ioBlurVal.textContent = `${state.introOutroBlur} px`;
      });

      uploadIoLogoBtn.addEventListener('click', () => ioLogoInput.click());
      ioLogoInput.addEventListener('change', (e) => {
        const file = e.target.files[0];
        if (!file) return;
        const img = new Image();
        img.onload = () => {
          state.introOutroLogoImg = img;
          resetIoLogoBtn.classList.remove('hidden');
          updateStatus(t('io_status_logo_ok'), '#2B303A');
        };
        img.src = URL.createObjectURL(file);
      });

      resetIoLogoBtn.addEventListener('click', () => {
        state.introOutroLogoImg = null;
        ioLogoInput.value = '';
        resetIoLogoBtn.classList.add('hidden');
        updateStatus(t('io_status_logo_reset'), '#8DA2B5');
      });

      ioArtistInput.addEventListener('input', (e) => {
        state.introOutroArtistText = e.target.value;
      });

      document.querySelectorAll('.io-prev-btn').forEach((btn) => {
        btn.addEventListener('click', () => {
          state.ioPreviewMode = btn.dataset.ioPreview;
          document.querySelectorAll('.io-prev-btn').forEach((b) => b.classList.toggle('active', b === btn));
        });
      });
    })();

    /* ========================================================================
       10. RENDER RANGE CONTROLS (CUSTOM START / FINISH TIME)
       ======================================================================== */
    (function setupRenderRangeControls() {
      const startInput = document.getElementById('renderStartInput');
      const endInput = document.getElementById('renderEndInput');
      const setStartBtn = document.getElementById('renderSetStartBtn');
      const setEndBtn = document.getElementById('renderSetEndBtn');
      const resetBtn = document.getElementById('renderRangeResetBtn');
      const badgeEl = document.getElementById('renderRangeDurBadge');

      function parseTimeInput(str) {
        const s = (str || '').trim();
        if (!s) return null;
        if (s.includes(':')) {
          const parts = s.split(':').map(Number);
          if (parts.some((n) => isNaN(n) || n < 0)) return NaN;
          if (parts.length === 2) return parts[0] * 60 + parts[1];
          if (parts.length === 3) return parts[0] * 3600 + parts[1] * 60 + parts[2];
          return NaN;
        }
        const num = Number(s);
        return (isNaN(num) || num < 0) ? NaN : num;
      }

      function syncRangeBadge() {
        const fullDur = (state.hasAudio && htmlAudio.duration) ? htmlAudio.duration : 0;
        if (!fullDur) {
          badgeEl.textContent = (state.renderEndSec === null && state.renderStartSec === 0)
            ? t('render_range_full')
            : `${formatTime(state.renderStartSec)} → ${state.renderEndSec !== null ? formatTime(state.renderEndSec) : t('render_end_placeholder')}`;
          return;
        }
        const st = Math.max(0, Math.min(fullDur, state.renderStartSec || 0));
        const en = state.renderEndSec !== null ? Math.max(st, Math.min(fullDur, state.renderEndSec)) : fullDur;
        if (st <= 0.01 && en >= fullDur - 0.01) {
          badgeEl.textContent = `${t('render_range_full')} (${formatTime(fullDur)})`;
        } else {
          badgeEl.textContent = `${formatTime(Math.max(0, en - st))}`;
        }
      }

      function applyStartFromInput() {
        const parsed = parseTimeInput(startInput.value);
        if (parsed === null || isNaN(parsed)) {
          state.renderStartSec = 0;
          startInput.value = '00:00';
        } else {
          const maxDur = (state.hasAudio && htmlAudio.duration) ? Math.max(0, htmlAudio.duration - 0.1) : parsed;
          const clamped = Math.max(0, Math.min(maxDur, parsed));
          state.renderStartSec = clamped;
          startInput.value = formatTime(clamped);
          if (state.renderEndSec !== null && state.renderEndSec <= clamped) {
            const nextEnd = (state.hasAudio && htmlAudio.duration) ? htmlAudio.duration : null;
            state.renderEndSec = nextEnd;
            endInput.value = nextEnd !== null ? formatTime(nextEnd) : '';
          }
        }
        syncRangeBadge();
      }

      function applyEndFromInput() {
        const parsed = parseTimeInput(endInput.value);
        if (parsed === null) {
          state.renderEndSec = null;
          endInput.value = '';
        } else if (isNaN(parsed)) {
          endInput.value = state.renderEndSec !== null ? formatTime(state.renderEndSec) : '';
        } else {
          const fullDur = (state.hasAudio && htmlAudio.duration) ? htmlAudio.duration : parsed;
          const minEnd = Math.min(fullDur, (state.renderStartSec || 0) + 0.1);
          const clamped = Math.max(minEnd, Math.min(fullDur, parsed));
          state.renderEndSec = clamped;
          endInput.value = formatTime(clamped);
        }
        syncRangeBadge();
      }

      startInput.addEventListener('change', applyStartFromInput);
      endInput.addEventListener('change', applyEndFromInput);

      setStartBtn.addEventListener('click', () => {
        if (!state.hasAudio) return;
        const cur = htmlAudio.currentTime || 0;
        startInput.value = formatTime(cur);
        applyStartFromInput();
      });

      setEndBtn.addEventListener('click', () => {
        if (!state.hasAudio) return;
        const cur = htmlAudio.currentTime || 0;
        endInput.value = formatTime(cur);
        applyEndFromInput();
      });

      resetBtn.addEventListener('click', () => {
        state.renderStartSec = 0;
        state.renderEndSec = null;
        startInput.value = '00:00';
        endInput.value = '';
        syncRangeBadge();
      });

      htmlAudio.addEventListener('loadedmetadata', () => {
        state.renderStartSec = 0;
        state.renderEndSec = null;
        startInput.value = '00:00';
        endInput.value = '';
        syncRangeBadge();
      });

      window._syncRenderRangeBadge = syncRangeBadge;
      syncRangeBadge();
    })();

    /* ========================================================================
       11. TOP APP TABS (VISUALIZER STUDIO / UNAMED) WITH SMOOTH TRANSITION
       ======================================================================== */
    (function setupAppTabs() {
      const tabBar = document.getElementById('appTabBar');
      const indicator = document.getElementById('appTabIndicator');
      const buttons = Array.from(tabBar.querySelectorAll('.app-tab-btn'));
      const panels = Array.from(document.querySelectorAll('.app-tab-panel'));
      let activeTab = 'visualizer';
      let switchTimer = null;

      function syncIndicator(btn) {
        if (!btn || !indicator) return;
        const barRect = tabBar.getBoundingClientRect();
        const btnRect = btn.getBoundingClientRect();
        const x = btnRect.left - barRect.left - 3;
        indicator.style.width = `${btnRect.width}px`;
        indicator.style.transform = `translateX(${x}px)`;
      }

      function switchTab(targetName) {
        if (targetName === activeTab) return;
        activeTab = targetName;

        const targetBtn = buttons.find((b) => b.dataset.tabTarget === targetName);
        buttons.forEach((b) => {
          const isAct = b === targetBtn;
          b.classList.toggle('is-active', isAct);
          b.setAttribute('aria-selected', String(isAct));
        });
        syncIndicator(targetBtn);

        if (switchTimer) clearTimeout(switchTimer);

        const currentPanel = panels.find((p) => !p.classList.contains('is-hidden'));
        const nextPanel = panels.find((p) => p.dataset.tabPanel === targetName);
        if (!nextPanel) return;

        const tabOrder = ['visualizer', 'cover'];
        const prevName = currentPanel ? currentPanel.dataset.tabPanel : 'visualizer';
        const goingRight = tabOrder.indexOf(targetName) > tabOrder.indexOf(prevName);

        if (currentPanel) {
          currentPanel.classList.remove('is-active', 'slide-in-from-left', 'slide-in-from-right');
          currentPanel.classList.add(goingRight ? 'slide-out-left' : 'slide-out-right');
          switchTimer = setTimeout(() => {
            currentPanel.classList.add('is-hidden');
            currentPanel.classList.remove('slide-out-left', 'slide-out-right');

            nextPanel.classList.remove('is-hidden', 'slide-out-left', 'slide-out-right', 'is-active');
            nextPanel.classList.add(goingRight ? 'slide-in-from-right' : 'slide-in-from-left');
            void nextPanel.offsetWidth;
            requestAnimationFrame(() => {
              nextPanel.classList.remove('slide-in-from-right', 'slide-in-from-left');
              nextPanel.classList.add('is-active');
              if (targetName === 'visualizer' && typeof applyPreviewZoom === 'function') {
                applyPreviewZoom(state.previewZoom);
              }
              if (targetName === 'cover' && typeof window._renderCoverCanvas === 'function') {
                window._renderCoverCanvas();
              }
            });
          }, 170);
        } else {
          nextPanel.classList.remove('is-hidden');
          requestAnimationFrame(() => nextPanel.classList.add('is-active'));
        }
      }

      buttons.forEach((btn) => {
        btn.addEventListener('click', () => switchTab(btn.dataset.tabTarget));
      });

      window._syncAppTabIndicator = () => {
        const curBtn = buttons.find((b) => b.dataset.tabTarget === activeTab);
        syncIndicator(curBtn);
      };
      const initialBtn = buttons.find((b) => b.classList.contains('is-active')) || buttons[0];
      syncIndicator(initialBtn);
      window.addEventListener('resize', window._syncAppTabIndicator);
    })();

    /* ========================================================================
       12. COVER ART STUDIO ENGINE (THUMBNAIL & ALBUM COVER EDITOR)
       ======================================================================== */
    (function setupCoverArtStudio() {
      const cCanvas = document.getElementById('coverCanvas');
      if (!cCanvas) return;
      const cCtx = cCanvas.getContext('2d');
      const resLabel = document.getElementById('coverResLabel');

      const cState = {
        ratio: '16:9',
        bgColor: '#F7F6F2',
        bgImage: null,
        bgBlur: 0,
        bgDim: 25,
        darkCanvas: false,
        showFrame: true,
        showVignette: false,
        title: 'Afternoon Clouds / 午後のくもり',
        artist: 'Kumori / くもり',
        tag: 'SINGLE • 2026',
        fontFamily: 'default',
        textBold: false,
        textItalic: false,
        textStroke: false,
        textStrokeColor: '#14171C',
        textSpacing: 0,
        fxGlow: false,
        fxShadow: false,
        fxPower: 18,
        fxGlowColor: '#8DA2B5',
        logoImg: null,
        colors: {
          title: null,
          artist: null,
          tag: null,
          logo: null,
          frame: null,
        },
        activeEl: 'logo',
        selectedEl: null,
        layout: {
          logo:  { x: 0.5, y: 0.34, scale: 1.0 },
          title: { x: 0.5, y: 0.62, scale: 1.0 },
          tag:   { x: 0.5, y: 0.84, scale: 1.0 },
          motif: { x: 0.5, y: 0.50, scale: 1.0 },
        },
        visible: {
          logo: true,
          title: true,
          tag: true,
          motif: true,
        },
      };

      const cBoxes = {
        logo:  { x: 0, y: 0, w: 0, h: 0 },
        title: { x: 0, y: 0, w: 0, h: 0 },
        tag:   { x: 0, y: 0, w: 0, h: 0 },
        motif: { x: 0, y: 0, w: 0, h: 0 },
      };

      const cDrag = { mode: null, target: null, startX: 0, startY: 0, origX: 0.5, origY: 0.5, origScale: 1, snappedX: false };

      function getDefaultCoverLayout(ratio) {
        if (ratio === '1:1') {
          return {
            logo:  { x: 0.5, y: 0.36, scale: 1.05 },
            title: { x: 0.5, y: 0.64, scale: 0.95 },
            tag:   { x: 0.5, y: 0.84, scale: 1.0 },
            motif: { x: 0.5, y: 0.50, scale: 1.0 },
          };
        }
        if (ratio === '9:16') {
          return {
            logo:  { x: 0.5, y: 0.32, scale: 1.0 },
            title: { x: 0.5, y: 0.56, scale: 0.92 },
            tag:   { x: 0.5, y: 0.82, scale: 1.0 },
            motif: { x: 0.5, y: 0.50, scale: 0.85 },
          };
        }
        return {
          logo:  { x: 0.5, y: 0.34, scale: 1.0 },
          title: { x: 0.5, y: 0.62, scale: 1.0 },
          tag:   { x: 0.5, y: 0.84, scale: 1.0 },
          motif: { x: 0.5, y: 0.50, scale: 1.0 },
        };
      }

      const coverWidthInput = document.getElementById('coverWidthInput');
      const coverHeightInput = document.getElementById('coverHeightInput');

      function setCoverDimensions(w, h) {
        const cw = Math.max(500, Math.min(4096, Math.round(Number(w) || 1920)));
        const ch = Math.max(500, Math.min(4096, Math.round(Number(h) || 1080)));
        cCanvas.width = cw;
        cCanvas.height = ch;
        if (coverWidthInput) coverWidthInput.value = String(cw);
        if (coverHeightInput) coverHeightInput.value = String(ch);
        if (resLabel) resLabel.textContent = `${cw} × ${ch}`;
      }

      function applyCoverSize() {
        let w = 1920, h = 1080;
        if (cState.ratio === '1:1') { w = 3000; h = 3000; }
        else if (cState.ratio === '9:16') { w = 1080; h = 1920; }
        setCoverDimensions(w, h);
      }

      if (coverWidthInput && coverHeightInput) {
        const onDimChange = () => {
          setCoverDimensions(coverWidthInput.value, coverHeightInput.value);
          renderCover();
        };
        coverWidthInput.addEventListener('change', onDimChange);
        coverHeightInput.addEventListener('change', onDimChange);
      }
      const res3kBtn = document.getElementById('coverResPreset3kBtn');
      if (res3kBtn) {
        res3kBtn.addEventListener('click', () => {
          cState.ratio = '1:1';
          document.querySelectorAll('.cover-ratio-btn').forEach((b) => b.classList.toggle('active', b.dataset.coverRatio === '1:1'));
          setCoverDimensions(3000, 3000);
          cState.layout = getDefaultCoverLayout('1:1');
          syncCoverElUI(cState.activeEl);
          renderCover();
        });
      }

      function drawCoverLogo(cx, cy, scale, primaryColor, accentColor) {
        cCtx.save();
        cCtx.translate(cx, cy);
        cCtx.scale(scale, scale);
        cCtx.translate(-32, -24);
        cCtx.lineCap = 'round';
        cCtx.lineJoin = 'round';
        cCtx.strokeStyle = primaryColor;
        cCtx.lineWidth = 3.2;
        cCtx.stroke(new Path2D('M18 38H44C50.6274 38 56 32.6274 56 26C56 20.1 51.7 15.2 46 14.2C44.2 8.9 39.2 5 33.2 5C25.9 5 20 10.9 20 18.2C20 18.7 20 19.2 20.1 19.7C14.4 20.4 10 25.2 10 31C10 34.9 13.6 38 18 38Z'));
        cCtx.stroke(new Path2D('M36 30V11L46 15'));
        cCtx.beginPath();
        cCtx.arc(32.5, 30, 4, 0, Math.PI * 2);
        cCtx.fillStyle = primaryColor;
        cCtx.fill();
        cCtx.strokeStyle = accentColor;
        cCtx.stroke(new Path2D('M24 38H34C38 38 41 35.5 42.5 32.5'));
        cCtx.restore();
      }

      function renderCover(isExport = false) {
        const w = cCanvas.width;
        const h = cCanvas.height;
        const minDim = Math.min(w, h);
        const resScale = minDim / 1080;

        const primary = cState.darkCanvas ? '#F7F6F2' : '#242933';
        const accent  = cState.darkCanvas ? '#B0C4D8' : '#7F95AA';
        const mist    = cState.darkCanvas ? 'rgba(247, 246, 242, 0.22)' : '#DDE3E8';
        const frameCol = cState.colors.frame || accent;

        // 1. Background
        cCtx.fillStyle = cState.bgColor;
        cCtx.fillRect(0, 0, w, h);

        if (cState.bgImage) {
          cCtx.save();
          const img = cState.bgImage;
          const ir = img.width / img.height;
          const cr = w / h;
          let dw, dh, ox, oy;
          if (ir > cr) { dh = h; dw = h * ir; ox = (w - dw) / 2; oy = 0; }
          else { dw = w; dh = w / ir; ox = 0; oy = (h - dh) / 2; }
          const pad = cState.bgBlur > 0 ? cState.bgBlur * 2 : 0;
          if (cState.bgBlur > 0) cCtx.filter = `blur(${cState.bgBlur}px)`;
          cCtx.drawImage(img, ox - pad, oy - pad, dw + pad * 2, dh + pad * 2);
          cCtx.restore();

          if (cState.bgDim > 0) {
            cCtx.fillStyle = cState.darkCanvas
              ? `rgba(18, 21, 26, ${cState.bgDim / 100})`
              : `rgba(247, 246, 242, ${cState.bgDim / 100})`;
            cCtx.fillRect(0, 0, w, h);
          }
        }

        // 2. Subtle Vignette
        if (cState.showVignette) {
          const grad = cCtx.createRadialGradient(w / 2, h / 2, minDim * 0.25, w / 2, h / 2, Math.max(w, h) * 0.72);
          grad.addColorStop(0, 'rgba(0,0,0,0)');
          grad.addColorStop(1, cState.darkCanvas ? 'rgba(0,0,0,0.48)' : 'rgba(43,48,58,0.16)');
          cCtx.fillStyle = grad;
          cCtx.fillRect(0, 0, w, h);
        }

        // 3. Editorial Frame
        if (cState.showFrame) {
          const inset = Math.round(48 * resScale);
          const tick = Math.round(18 * resScale);
          cCtx.save();
          cCtx.strokeStyle = mist;
          cCtx.lineWidth = Math.max(1.5, 1.8 * resScale);
          cCtx.strokeRect(inset, inset, w - inset * 2, h - inset * 2);
          cCtx.strokeStyle = frameCol;
          cCtx.globalAlpha = 0.7;
          cCtx.lineWidth = Math.max(2, 2.6 * resScale);
          for (const [cx, cy, dx, dy] of [
            [inset, inset, 1, 1], [w - inset, inset, -1, 1],
            [inset, h - inset, 1, -1], [w - inset, h - inset, -1, -1],
          ]) {
            cCtx.beginPath();
            cCtx.moveTo(cx, cy + dy * tick);
            cCtx.lineTo(cx, cy);
            cCtx.lineTo(cx + dx * tick, cy);
            cCtx.stroke();
          }
          cCtx.restore();
        }

        // 4. Minimalist Side Cloud-Line Motifs (Movable & Resizable as a group)
        if (!cState.visible.motif) {
          cBoxes.motif = { x: 0, y: 0, w: 0, h: 0 };
        } else {
          const mp = cState.layout.motif;
          const mScale = mp.scale * resScale;
          const mx = mp.x * w;
          const my = mp.y * h;
          const span = Math.min(w * 0.42, 420 * resScale) * mp.scale;
          const lineLen = 96 * mScale;
          withAssetFX(cCtx, cState, resScale, () => {
          cCtx.save();
          cCtx.strokeStyle = frameCol;
          cCtx.fillStyle = frameCol;
          cCtx.globalAlpha = 0.55;
          cCtx.lineWidth = Math.max(1.6, 2.2 * mScale);
          cCtx.lineCap = 'round';
          // Left motif
          cCtx.beginPath();
          cCtx.moveTo(mx - span, my - 8 * mScale);
          cCtx.lineTo(mx - span + lineLen, my - 8 * mScale);
          cCtx.moveTo(mx - span + 24 * mScale, my + 8 * mScale);
          cCtx.lineTo(mx - span + lineLen + 14 * mScale, my + 8 * mScale);
          cCtx.stroke();
          cCtx.beginPath();
          cCtx.arc(mx - span + lineLen + 10 * mScale, my - 8 * mScale, 2.8 * mScale, 0, Math.PI * 2);
          cCtx.fill();
          // Right motif
          cCtx.beginPath();
          cCtx.moveTo(mx + span, my - 8 * mScale);
          cCtx.lineTo(mx + span - lineLen, my - 8 * mScale);
          cCtx.moveTo(mx + span - 24 * mScale, my + 8 * mScale);
          cCtx.lineTo(mx + span - lineLen - 14 * mScale, my + 8 * mScale);
          cCtx.stroke();
          cCtx.beginPath();
          cCtx.arc(mx + span - lineLen - 10 * mScale, my - 8 * mScale, 2.8 * mScale, 0, Math.PI * 2);
          cCtx.fill();
          cCtx.restore();
          });
          cBoxes.motif = { x: mx - span, y: my - 24 * mScale, w: span * 2, h: 48 * mScale };
        }

        // 5. Logo
        if (!cState.visible.logo) {
          cBoxes.logo = { x: 0, y: 0, w: 0, h: 0 };
        } else {
          const lp = cState.layout.logo;
          const lx = lp.x * w;
          const ly = lp.y * h;
          const lScale = resScale * 3.1 * lp.scale;
          let lw = 64 * lScale, lh = 48 * lScale;
          if (cState.logoImg) {
            const target = 76 * lScale;
            const asp = cState.logoImg.width / Math.max(1, cState.logoImg.height);
            lw = asp >= 1 ? target : target * asp;
            lh = asp >= 1 ? target / asp : target;
            withAssetFX(cCtx, cState, resScale, () => {
              cCtx.drawImage(cState.logoImg, lx - lw / 2, ly - lh / 2, lw, lh);
            });
          } else {
            withAssetFX(cCtx, cState, resScale, () => {
              drawCoverLogo(lx, ly, lScale, cState.colors.logo || primary, accent);
            });
          }
          cBoxes.logo = { x: lx - lw / 2, y: ly - lh / 2, w: lw, h: lh };
        }

        // 6. Title & Artist
        if (!cState.visible.title) {
          cBoxes.title = { x: 0, y: 0, w: 0, h: 0 };
        } else {
          const tp = cState.layout.title;
          const tx = tp.x * w;
          const ty = tp.y * h;
          const titleSz = Math.round(minDim * (cState.ratio === '1:1' ? 0.056 : 0.062) * tp.scale);
          const artistSz = Math.round(minDim * 0.028 * tp.scale);
          const gap = 64 * resScale * tp.scale;
          cCtx.save();
          cCtx.textAlign = 'center';
          cCtx.textBaseline = 'middle';
          cCtx.font = buildCanvasFont(700, titleSz, cState.fontFamily, cState.textBold, cState.textItalic);
          cCtx.fillStyle = cState.colors.title || primary;
          const tText = cState.title || 'Untitled';
          if ('letterSpacing' in cCtx) cCtx.letterSpacing = `${((cState.textSpacing || 0) * resScale).toFixed(1)}px`;
          const tw = cCtx.measureText(tText).width;
          withAssetFX(cCtx, cState, resScale, () => {
            drawStyledCanvasText(cCtx, tText, tx, ty - gap * 0.44, titleSz, cState, resScale);
          });

          const dw = 44 * resScale * tp.scale;
          cCtx.strokeStyle = cState.colors.artist || accent;
          cCtx.globalAlpha = 0.6;
          cCtx.lineWidth = Math.max(1.5, 2.2 * resScale * tp.scale);
          cCtx.lineCap = 'round';
          cCtx.beginPath();
          cCtx.moveTo(tx - dw / 2, ty + gap * 0.14);
          cCtx.lineTo(tx + dw / 2, ty + gap * 0.14);
          cCtx.stroke();
          cCtx.globalAlpha = 1;

          cCtx.font = buildCanvasFont(500, artistSz, cState.fontFamily, cState.textBold, cState.textItalic);
          cCtx.fillStyle = cState.colors.artist || accent;
          const aText = cState.artist || 'Kumori / くもり';
          if ('letterSpacing' in cCtx) cCtx.letterSpacing = `${((cState.textSpacing || 0) * resScale).toFixed(1)}px`;
          const aw = cCtx.measureText(aText).width;
          withAssetFX(cCtx, cState, resScale, () => {
            drawStyledCanvasText(cCtx, aText, tx, ty + gap * 0.72, artistSz, cState, resScale);
          });
          cCtx.restore();

          const bw = Math.max(tw, aw, 180 * resScale) + 36 * resScale;
          const bh = titleSz + gap + artistSz * 0.9;
          cBoxes.title = { x: tx - bw / 2, y: ty - bh / 2, w: bw, h: bh };
        }

        // 7. Badge / Tag Pill
        if (!cState.visible.tag || !(cState.tag || '').trim()) {
          cBoxes.tag = { x: 0, y: 0, w: 0, h: 0 };
        } else {
          const gp = cState.layout.tag;
          const gx = gp.x * w;
          const gy = gp.y * h;
          const gSz = Math.round(minDim * 0.021 * gp.scale);
          cCtx.save();
          cCtx.font = buildCanvasFont(600, gSz, cState.fontFamily, cState.textBold, cState.textItalic);
          if ('letterSpacing' in cCtx) cCtx.letterSpacing = `${(((cState.textSpacing || 0) + 2.5) * resScale).toFixed(1)}px`;
          const gText = cState.tag;
          const gw = cCtx.measureText(gText).width + 36 * resScale * gp.scale;
          const gh = gSz + 22 * resScale * gp.scale;
          const tCol = cState.colors.tag || accent;
          withAssetFX(cCtx, cState, resScale, () => {
            cCtx.strokeStyle = tCol;
            cCtx.lineWidth = Math.max(1.5, 2 * resScale);
            cCtx.beginPath();
            cCtx.roundRect(gx - gw / 2, gy - gh / 2, gw, gh, gh / 2);
            cCtx.stroke();
            cCtx.textAlign = 'center';
            cCtx.textBaseline = 'middle';
            cCtx.fillStyle = tCol;
            drawStyledCanvasText(cCtx, gText, gx, gy + 1 * resScale, gSz, cState, resScale, 2.5);
          });
          cCtx.restore();
          cBoxes.tag = { x: gx - gw / 2, y: gy - gh / 2, w: gw, h: gh };
        }

        // 8. Selection Box & Resize Handle (Preview Only)
        if (!isExport && cState.selectedEl && cState.visible[cState.selectedEl]) {
          const b = cBoxes[cState.selectedEl];
          if (b && b.w > 0) {
            const pad = 12 * resScale;
            const bx = b.x - pad, by = b.y - pad, bw = b.w + pad * 2, bh = b.h + pad * 2;
            cCtx.save();
            if (cDrag.snappedX) {
              cCtx.beginPath();
              cCtx.setLineDash([8 * resScale, 6 * resScale]);
              cCtx.strokeStyle = '#8DA2B5';
              cCtx.lineWidth = 2 * resScale;
              cCtx.moveTo(w / 2, 0);
              cCtx.lineTo(w / 2, h);
              cCtx.stroke();
            }
            cCtx.setLineDash([8 * resScale, 6 * resScale]);
            cCtx.strokeStyle = cState.darkCanvas ? 'rgba(247,246,242,0.85)' : 'rgba(43,48,58,0.75)';
            cCtx.lineWidth = 2 * resScale;
            cCtx.strokeRect(bx, by, bw, bh);
            cCtx.setLineDash([]);
            const hr = 10 * resScale;
            cCtx.beginPath();
            cCtx.arc(bx + bw, by + bh, hr, 0, Math.PI * 2);
            cCtx.fillStyle = '#F7F6F2';
            cCtx.fill();
            cCtx.lineWidth = 2.5 * resScale;
            cCtx.strokeStyle = '#2B303A';
            cCtx.stroke();
            cCtx.restore();
          }
        }
      }

      const coverElNameMap = {
        logo: () => t('pill_logo'),
        title: () => t('pill_title'),
        tag: () => t('pill_tag'),
        motif: () => t('cover_pill_motif'),
      };

      const inkBtn = document.getElementById('coverInkToggle');
      const selElName = document.getElementById('coverSelElName');
      const elScaleSlider = document.getElementById('coverElScaleSlider');
      const elScaleVal = document.getElementById('coverElScaleVal');
      const toggleVisBtn = document.getElementById('coverToggleVisBtn');
      const toggleVisLabel = document.getElementById('coverToggleVisLabel');

      function syncCoverInk() {
        inkBtn.textContent = cState.darkCanvas ? t('ink_light') : t('ink_dark');
        inkBtn.classList.toggle('active', cState.darkCanvas);
      }

      function syncCoverElUI(key) {
        cState.activeEl = key;
        if (selElName) selElName.textContent = coverElNameMap[key] ? coverElNameMap[key]() : key;
        const sc = cState.layout[key].scale;
        elScaleSlider.value = sc;
        elScaleVal.textContent = `${Math.round(sc * 100)}%`;
        const isVis = !!cState.visible[key];
        toggleVisLabel.textContent = isVis ? t('vis_shown') : t('vis_hidden');
        toggleVisBtn.classList.toggle('active', !isVis);
        document.querySelectorAll('.cover-el-btn').forEach((b) => {
          b.classList.toggle('active', b.dataset.coverEl === key);
          b.classList.toggle('el-hidden', !cState.visible[b.dataset.coverEl]);
        });
      }

      // Wire Controls
      inkBtn.addEventListener('click', () => { cState.darkCanvas = !cState.darkCanvas; syncCoverInk(); renderCover(); });

      document.querySelectorAll('.cover-ratio-btn').forEach((btn) => {
        btn.addEventListener('click', () => {
          cState.ratio = btn.dataset.coverRatio;
          document.querySelectorAll('.cover-ratio-btn').forEach((b) => b.classList.toggle('active', b === btn));
          applyCoverSize();
          cState.layout = getDefaultCoverLayout(cState.ratio);
          syncCoverElUI(cState.activeEl);
          renderCover();
        });
      });

      const bgColorPicker = document.getElementById('coverBgColorPicker');
      document.querySelectorAll('.cover-bg-swatch').forEach((btn) => {
        btn.addEventListener('click', () => {
          cState.bgColor = btn.dataset.coverBg;
          cState.darkCanvas = btn.dataset.light === 'true';
          bgColorPicker.value = cState.bgColor;
          syncCoverInk();
          renderCover();
        });
      });
      bgColorPicker.addEventListener('input', (e) => { cState.bgColor = e.target.value; renderCover(); });

      const bgInput = document.getElementById('coverBgInput');
      const resetBgBtn = document.getElementById('coverResetBgBtn');
      const bgImgControls = document.getElementById('coverBgImgControls');
      document.getElementById('coverUploadBgBtn').addEventListener('click', () => bgInput.click());
      bgInput.addEventListener('change', (e) => {
        const file = e.target.files[0];
        if (!file) return;
        const img = new Image();
        img.onload = () => {
          cState.bgImage = img;
          resetBgBtn.classList.remove('hidden');
          bgImgControls.classList.remove('hidden');
          renderCover();
        };
        img.src = URL.createObjectURL(file);
      });
      resetBgBtn.addEventListener('click', () => {
        cState.bgImage = null;
        bgInput.value = '';
        resetBgBtn.classList.add('hidden');
        bgImgControls.classList.add('hidden');
        renderCover();
      });

      document.getElementById('coverBgBlurSlider').addEventListener('input', (e) => {
        cState.bgBlur = parseInt(e.target.value, 10);
        document.getElementById('coverBgBlurVal').textContent = `${cState.bgBlur} px`;
        renderCover();
      });
      document.getElementById('coverBgDimSlider').addEventListener('input', (e) => {
        cState.bgDim = parseInt(e.target.value, 10);
        document.getElementById('coverBgDimVal').textContent = `${cState.bgDim}%`;
        renderCover();
      });

      document.getElementById('coverFrameToggle').addEventListener('click', (e) => {
        cState.showFrame = !cState.showFrame;
        e.currentTarget.classList.toggle('active', cState.showFrame);
        renderCover();
      });
      document.getElementById('coverVignetteToggle').addEventListener('click', (e) => {
        cState.showVignette = !cState.showVignette;
        e.currentTarget.classList.toggle('active', cState.showVignette);
        renderCover();
      });

      const logoInput = document.getElementById('coverLogoInput');
      const resetLogoBtn = document.getElementById('coverResetLogoBtn');
      document.getElementById('coverUploadLogoBtn').addEventListener('click', () => logoInput.click());
      logoInput.addEventListener('change', (e) => {
        const file = e.target.files[0];
        if (!file) return;
        const img = new Image();
        img.onload = () => {
          cState.logoImg = img;
          resetLogoBtn.classList.remove('hidden');
          renderCover();
        };
        img.src = URL.createObjectURL(file);
      });
      resetLogoBtn.addEventListener('click', () => {
        cState.logoImg = null;
        logoInput.value = '';
        resetLogoBtn.classList.add('hidden');
        renderCover();
      });

      document.getElementById('coverTitleInput').addEventListener('input', (e) => { cState.title = e.target.value; renderCover(); });
      document.getElementById('coverArtistInput').addEventListener('input', (e) => { cState.artist = e.target.value; renderCover(); });
      document.getElementById('coverTagInput').addEventListener('input', (e) => { cState.tag = e.target.value; renderCover(); });

      createCustomDropdown({
        wrapId: 'coverFontWrap',
        triggerId: 'coverFontTriggerBtn',
        labelId: 'coverFontTriggerLabel',
        chevronId: 'coverFontChevron',
        panelId: 'coverFontMenuPanel',
        initialValue: cState.fontFamily,
        options: FONT_DROPDOWN_OPTIONS,
        onSelect: (val) => {
          cState.fontFamily = val;
          renderCover();
          if (document.fonts && document.fonts.load) {
            document.fonts.load(`700 48px ${getCanvasFontCSS(val)}`).then(() => renderCover()).catch(() => {});
          }
        },
      });

      function syncCoverTextFxUI() {
        document.getElementById('coverBoldBtn').classList.toggle('active', cState.textBold);
        document.getElementById('coverItalicBtn').classList.toggle('active', cState.textItalic);
        document.getElementById('coverStrokeBtn').classList.toggle('active', cState.textStroke);
        document.getElementById('coverGlowBtn').classList.toggle('active', cState.fxGlow);
        document.getElementById('coverShadowBtn').classList.toggle('active', cState.fxShadow);
      }

      document.getElementById('coverBoldBtn').addEventListener('click', () => { cState.textBold = !cState.textBold; syncCoverTextFxUI(); renderCover(); });
      document.getElementById('coverItalicBtn').addEventListener('click', () => { cState.textItalic = !cState.textItalic; syncCoverTextFxUI(); renderCover(); });
      document.getElementById('coverStrokeBtn').addEventListener('click', () => { cState.textStroke = !cState.textStroke; syncCoverTextFxUI(); renderCover(); });
      document.getElementById('coverGlowBtn').addEventListener('click', () => { cState.fxGlow = !cState.fxGlow; syncCoverTextFxUI(); renderCover(); });
      document.getElementById('coverShadowBtn').addEventListener('click', () => { cState.fxShadow = !cState.fxShadow; syncCoverTextFxUI(); renderCover(); });
      document.getElementById('coverStrokeColor').addEventListener('input', (e) => { cState.textStrokeColor = e.target.value; renderCover(); });
      document.getElementById('coverGlowColor').addEventListener('input', (e) => { cState.fxGlowColor = e.target.value; renderCover(); });
      document.getElementById('coverSpacingSlider').addEventListener('input', (e) => {
        cState.textSpacing = parseFloat(e.target.value);
        document.getElementById('coverSpacingVal').textContent = `${cState.textSpacing} px`;
        renderCover();
      });
      document.getElementById('coverFxPowerSlider').addEventListener('input', (e) => {
        cState.fxPower = parseInt(e.target.value, 10);
        document.getElementById('coverFxPowerVal').textContent = `${cState.fxPower} px`;
        renderCover();
      });

      document.querySelectorAll('.cover-el-btn').forEach((btn) => {
        btn.addEventListener('click', () => {
          const k = btn.dataset.coverEl;
          cState.selectedEl = cState.visible[k] ? k : null;
          syncCoverElUI(k);
          renderCover();
        });
      });

      toggleVisBtn.addEventListener('click', () => {
        const k = cState.activeEl;
        cState.visible[k] = !cState.visible[k];
        cState.selectedEl = cState.visible[k] ? k : null;
        syncCoverElUI(k);
        renderCover();
      });

      elScaleSlider.addEventListener('input', (e) => {
        const k = cState.activeEl;
        cState.layout[k].scale = parseFloat(e.target.value);
        elScaleVal.textContent = `${Math.round(cState.layout[k].scale * 100)}%`;
        renderCover();
      });

      document.getElementById('coverResetLayoutBtn').addEventListener('click', () => {
        cState.layout = getDefaultCoverLayout(cState.ratio);
        cState.visible = { logo: true, title: true, tag: true, motif: true };
        syncCoverElUI(cState.activeEl);
        renderCover();
      });

      [
        ['coverColorTitle', 'title'],
        ['coverColorArtist', 'artist'],
        ['coverColorTag', 'tag'],
        ['coverColorLogo', 'logo'],
        ['coverColorFrame', 'frame'],
      ].forEach(([id, key]) => {
        document.getElementById(id).addEventListener('input', (e) => {
          cState.colors[key] = e.target.value;
          renderCover();
        });
      });

      document.getElementById('coverResetColorsBtn').addEventListener('click', () => {
        cState.colors = { title: null, artist: null, tag: null, logo: null, frame: null };
        document.getElementById('coverColorTitle').value = '#242933';
        document.getElementById('coverColorArtist').value = '#7F95AA';
        document.getElementById('coverColorTag').value = '#7F95AA';
        document.getElementById('coverColorLogo').value = '#242933';
        document.getElementById('coverColorFrame').value = '#7F95AA';
        cState.textStrokeColor = '#14171C';
        cState.fxGlowColor = '#8DA2B5';
        document.getElementById('coverStrokeColor').value = '#14171C';
        document.getElementById('coverGlowColor').value = '#8DA2B5';
        renderCover();
      });

      // Canvas Drag & Corner Resize
      function ptOf(e) {
        const r = cCanvas.getBoundingClientRect();
        return { x: ((e.clientX - r.left) / r.width) * cCanvas.width, y: ((e.clientY - r.top) / r.height) * cCanvas.height };
      }
      function nearHandle(pt, k) {
        const b = cBoxes[k];
        if (!b || !b.w || !cState.visible[k]) return false;
        const rs = Math.min(cCanvas.width, cCanvas.height) / 1080;
        const pad = 12 * rs;
        return Math.hypot(pt.x - (b.x + b.w + pad), pt.y - (b.y + b.h + pad)) <= 24 * rs;
      }
      function hitCover(pt) {
        const rs = Math.min(cCanvas.width, cCanvas.height) / 1080;
        const pad = 14 * rs;
        for (const k of ['logo', 'title', 'tag', 'motif']) {
          if (!cState.visible[k]) continue;
          const b = cBoxes[k];
          if (b && b.w > 0 && pt.x >= b.x - pad && pt.x <= b.x + b.w + pad && pt.y >= b.y - pad && pt.y <= b.y + b.h + pad) return k;
        }
        return null;
      }

      cCanvas.addEventListener('pointerdown', (e) => {
        const pt = ptOf(e);
        if (cState.selectedEl && nearHandle(pt, cState.selectedEl)) {
          cDrag.mode = 'resize';
          cDrag.target = cState.selectedEl;
          cDrag.startX = pt.x; cDrag.startY = pt.y;
          cDrag.origScale = cState.layout[cDrag.target].scale;
          cCanvas.setPointerCapture(e.pointerId);
          cCanvas.style.cursor = 'nwse-resize';
          return;
        }
        const hit = hitCover(pt);
        if (hit) {
          cState.selectedEl = hit;
          syncCoverElUI(hit);
          cDrag.mode = 'move';
          cDrag.target = hit;
          cDrag.startX = pt.x; cDrag.startY = pt.y;
          cDrag.origX = cState.layout[hit].x;
          cDrag.origY = cState.layout[hit].y;
          cCanvas.setPointerCapture(e.pointerId);
          cCanvas.style.cursor = 'grabbing';
        } else {
          cState.selectedEl = null;
        }
        renderCover();
      });

      cCanvas.addEventListener('pointermove', (e) => {
        const pt = ptOf(e);
        if (cDrag.mode === 'move' && cDrag.target) {
          const k = cDrag.target;
          let nx = cDrag.origX + (pt.x - cDrag.startX) / cCanvas.width;
          const ny = cDrag.origY + (pt.y - cDrag.startY) / cCanvas.height;
          if (Math.abs(nx - 0.5) < 0.015) { nx = 0.5; cDrag.snappedX = true; } else { cDrag.snappedX = false; }
          cState.layout[k].x = Math.max(0.05, Math.min(0.95, nx));
          cState.layout[k].y = Math.max(0.05, Math.min(0.95, ny));
          renderCover();
          return;
        }
        if (cDrag.mode === 'resize' && cDrag.target) {
          const k = cDrag.target;
          const cx = cState.layout[k].x * cCanvas.width;
          const cy = cState.layout[k].y * cCanvas.height;
          const d0 = Math.max(20, Math.hypot(cDrag.startX - cx, cDrag.startY - cy));
          const d1 = Math.max(10, Math.hypot(pt.x - cx, pt.y - cy));
          cState.layout[k].scale = Math.max(0.4, Math.min(2.5, Math.round(cDrag.origScale * (d1 / d0) * 20) / 20));
          syncCoverElUI(k);
          renderCover();
          return;
        }
        if (cState.selectedEl && nearHandle(pt, cState.selectedEl)) cCanvas.style.cursor = 'nwse-resize';
        else if (hitCover(pt)) cCanvas.style.cursor = 'grab';
        else cCanvas.style.cursor = 'default';
      });

      function endCoverDrag(e) {
        if (!cDrag.mode) return;
        cDrag.mode = null; cDrag.target = null; cDrag.snappedX = false;
        cCanvas.style.cursor = 'default';
        try { cCanvas.releasePointerCapture(e.pointerId); } catch (_) {}
        renderCover();
      }
      cCanvas.addEventListener('pointerup', endCoverDrag);
      cCanvas.addEventListener('pointercancel', endCoverDrag);

      // Export PNG / JPG (clean frame without selection guides)
      function exportCoverImage(mime, ext) {
        renderCover(true);
        const safeTitle = (cState.title || 'kumori_cover').replace(/[^a-zA-Z0-9_\-぀-ヿ一-龯]+/g, '_');
        const tag = cState.ratio === '1:1' ? 'album' : (cState.ratio === '9:16' ? 'vertical' : 'thumbnail');
        const dataUrl = cCanvas.toDataURL(mime, 0.95);
        const a = document.createElement('a');
        a.href = dataUrl;
        a.download = `Kumori_${safeTitle}_${tag}.${ext}`;
        document.body.appendChild(a);
        a.click();
        a.remove();
        renderCover(false);
        updateStatus(`${t('cover_exported')} (${ext.toUpperCase()})`, '#2B303A');
      }

      // Platform Mock Preview (YouTube / Shorts / Spotify)
      let mockPlatform = 'youtube';
      const mockViewport = document.getElementById('coverMockViewport');
      const mockMeta = document.getElementById('coverMockMeta');

      function renderPlatformMock() {
        if (!mockViewport) return;
        const srcUrl = cCanvas.toDataURL('image/png');
        const title = cState.title || 'Afternoon Clouds / 午後のくもり';
        const artist = cState.artist || 'Kumori / くもり';
        const handle = state.handle || '@KumoriMusicWork';

        if (mockPlatform === 'youtube') {
          if (mockMeta) mockMeta.textContent = 'YouTube Feed • 16:9';
          mockViewport.innerHTML = `
            <div class="w-full max-w-[340px] flex flex-col gap-2">
              <div class="w-full aspect-video rounded-xl overflow-hidden border border-[#E5E9EC] bg-[#12151A]">
                <img src="${srcUrl}" alt="YouTube preview" class="w-full h-full object-cover block" />
              </div>
              <div class="flex items-start gap-2.5 px-0.5">
                <div class="w-7 h-7 rounded-full bg-[#8DA2B5]/30 border border-[#E5E9EC] shrink-0 flex items-center justify-center text-[0.625rem] font-bold text-[#2B303A]">K</div>
                <div class="min-w-0 flex-1">
                  <div class="text-xs font-semibold text-[#2B303A] truncate">${title}</div>
                  <div class="text-[0.6875rem] text-[#8DA2B5] truncate">${artist} • ${handle}</div>
                </div>
              </div>
            </div>
          `;
        } else if (mockPlatform === 'shorts') {
          if (mockMeta) mockMeta.textContent = 'YouTube Shorts • 9:16';
          mockViewport.innerHTML = `
            <div class="w-[152px] aspect-[9/16] rounded-2xl overflow-hidden border border-[#E5E9EC] bg-[#12151A] relative">
              <img src="${srcUrl}" alt="Shorts preview" class="w-full h-full object-cover block" />
              <div class="absolute inset-x-0 bottom-0 p-2.5 bg-gradient-to-t from-black/75 via-black/35 to-transparent text-left">
                <div class="text-[0.6875rem] font-semibold text-white truncate">${title}</div>
                <div class="text-[0.625rem] text-white/75 truncate">${artist}</div>
              </div>
            </div>
          `;
        } else {
          if (mockMeta) mockMeta.textContent = 'Spotify Cover • 1:1';
          mockViewport.innerHTML = `
            <div class="w-full max-w-[300px] flex items-center gap-3 p-2.5 rounded-xl bg-[#F7F6F2] border border-[#E5E9EC]">
              <div class="w-20 h-20 rounded-lg overflow-hidden border border-[#E5E9EC] bg-[#12151A] shrink-0">
                <img src="${srcUrl}" alt="Spotify preview" class="w-full h-full object-cover block" />
              </div>
              <div class="min-w-0 flex-1">
                <div class="text-xs font-semibold text-[#2B303A] truncate">${title}</div>
                <div class="text-[0.6875rem] text-[#8DA2B5] truncate">${artist}</div>
                <div class="mt-1.5 h-1 w-full rounded-full bg-[#E5E9EC] overflow-hidden">
                  <div class="h-full w-2/5 rounded-full bg-[#2B303A]"></div>
                </div>
              </div>
            </div>
          `;
        }
      }

      document.querySelectorAll('.cover-mock-btn').forEach((btn) => {
        btn.addEventListener('click', () => {
          mockPlatform = btn.dataset.mock;
          document.querySelectorAll('.cover-mock-btn').forEach((b) => b.classList.toggle('active', b === btn));
          renderPlatformMock();
        });
      });

      const _origRenderCover = renderCover;
      renderCover = function(isExport = false) {
        _origRenderCover(isExport);
        if (!isExport) renderPlatformMock();
      };

      document.getElementById('coverExportPngBtn').addEventListener('click', () => exportCoverImage('image/png', 'png'));
      document.getElementById('coverExportJpgBtn').addEventListener('click', () => exportCoverImage('image/jpeg', 'jpg'));

      window._renderCoverCanvas = () => renderCover(false);
      window._syncCoverStudioLang = () => {
        syncCoverInk();
        syncCoverElUI(cState.activeEl);
      };

      applyCoverSize();
      syncCoverInk();
      syncCoverElUI('logo');
      renderCover(false);
      renderPlatformMock();
    })();

    /* ========================================================================
       13. COLLAPSIBLE ISLANDS / CARDS (EXPAND & COLLAPSE + PERSIST)
       ======================================================================== */
    (function setupCollapsibleIslands() {
      const STORAGE_KEY = 'kumori_collapsed_islands_v1';
      let savedState = {};
      try {
        savedState = JSON.parse(localStorage.getItem(STORAGE_KEY) || '{}') || {};
      } catch (_) {
        savedState = {};
      }

      function persist() {
        try { localStorage.setItem(STORAGE_KEY, JSON.stringify(savedState)); } catch (_) {}
      }

      const targets = [];
      document.querySelectorAll('#rightStudioPane > div').forEach((el, i) => {
        targets.push({ el, key: `vis_card_${i}` });
      });
      document.querySelectorAll('#coverRightPane > div').forEach((el, i) => {
        targets.push({ el, key: `cover_card_${i}` });
      });
      const presetCard = document.getElementById('presetIslandCard');
      if (presetCard) targets.push({ el: presetCard, key: 'vis_preset_island' });
      const mockCard = document.getElementById('coverMockIslandCard');
      if (mockCard) targets.push({ el: mockCard, key: 'cover_mock_island' });

      targets.forEach(({ el: card, key }) => {
        const children = Array.from(card.children);
        if (children.length < 2) return;

        const header = children[0];
        const bodyNodes = children.slice(1);

        // Preserve original vertical gap class inside the collapsible body
        const gapMatch = card.className.match(/\bgap-[\w.\[\]]+\b/);
        const gapCls = gapMatch ? gapMatch[0] : 'gap-3';

        const wrap = document.createElement('div');
        wrap.className = 'card-collapse-wrap';
        const inner = document.createElement('div');
        inner.className = `card-collapse-inner flex flex-col ${gapCls}`;
        bodyNodes.forEach((node) => inner.appendChild(node));
        wrap.appendChild(inner);
        card.appendChild(wrap);

        // Add subtle minimalist chevron next to the header title
        const titleNode = header.firstElementChild;
        const chevron = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
        chevron.setAttribute('viewBox', '0 0 24 24');
        chevron.setAttribute('fill', 'none');
        chevron.setAttribute('stroke', 'currentColor');
        chevron.setAttribute('stroke-width', '2.4');
        chevron.setAttribute('stroke-linecap', 'round');
        chevron.setAttribute('stroke-linejoin', 'round');
        chevron.setAttribute('class', 'card-collapse-chevron');
        chevron.setAttribute('aria-hidden', 'true');
        chevron.innerHTML = '<polyline points="6 9 12 15 18 9"/>';

        const titleWrap = document.createElement('div');
        titleWrap.className = 'flex items-center gap-1.5 min-w-0';
        header.insertBefore(titleWrap, titleNode);
        titleWrap.appendChild(chevron);
        titleWrap.appendChild(titleNode);

        card.classList.add('collapsible-card');
        header.classList.add('card-collapse-header');

        let animTimer = null;
        function setCollapsed(collapsed, animate = true) {
          if (animTimer) clearTimeout(animTimer);
          if (animate) {
            card.classList.add('is-animating');
            animTimer = setTimeout(() => card.classList.remove('is-animating'), 310);
          }
          card.classList.toggle('is-collapsed', collapsed);
          header.setAttribute('aria-expanded', String(!collapsed));
          savedState[key] = collapsed;
          persist();
        }

        // Restore saved state immediately without animation
        if (savedState[key] === true) {
          setCollapsed(true, false);
        } else {
          header.setAttribute('aria-expanded', 'true');
        }

        header.addEventListener('click', (e) => {
          // Ignore clicks on buttons/inputs/links inside the header
          if (e.target.closest('button, input, select, a, label')) return;
          const nextState = !card.classList.contains('is-collapsed');
          setCollapsed(nextState, true);
        });
      });
    })();

    // Start render loop
    requestAnimationFrame(renderFrame);
