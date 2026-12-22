/* Coldwave landing page. No dependencies, nothing fetched from outside this folder. */
(function () {
  'use strict';
  var $ = function (id) { return document.getElementById(id); };
  var root = document.documentElement; root.classList.add('js');
  var reduced = window.matchMedia('(prefers-reduced-motion: reduce)');
  function mulberry32(a) { return function () { a |= 0; a = a + 0x6D2B79F5 | 0; var t = Math.imul(a ^ a >>> 15, 1 | a); t = t + Math.imul(t ^ t >>> 7, 61 | t) ^ t; return ((t ^ t >>> 14) >>> 0) / 4294967296; }; }
  function play(v) { var p = v.play(); if (p && p.catch) p.catch(function () {}); }
  function seen(el, fn, th) { if ('IntersectionObserver' in window) new IntersectionObserver(function (en) { fn(en[0].isIntersecting); }, { threshold: th || 0 }).observe(el); else fn(true); }

  /* the live wall needs WebAssembly and WebGPU or WebGL2; without them the recorded wall stands in */
  var cw = $('cw'), rec = $('rec'), liveOk = false;
  if (cw) {
    try { liveOk = typeof WebAssembly === 'object' && typeof WebAssembly.compileStreaming === 'function' && (!!navigator.gpu || (function () { var c = document.createElement('canvas'), g = c.getContext('webgl2'); if (g) { var x = g.getExtension('WEBGL_lose_context'); if (x) x.loseContext(); } return !!g; })()); } catch (e) { liveOk = false; }
    if (/[?&]live=off\b/.test(location.search)) liveOk = false;
    if (!liveOk) { cw.removeAttribute('data-coldwave-wall'); root.classList.add('no-live'); }
  }

  /* ---------- the header's menu on a phone: a tap or a key opens and closes it, Escape closes ---------- */
  (function () {
    var top = document.querySelector('.top'), button = top && top.querySelector('.top-menu'); if (!button) return;
    function set(open) { top.classList.toggle('open', open); button.setAttribute('aria-expanded', open); }
    button.addEventListener('click', function () { set(!top.classList.contains('open')); });
    document.addEventListener('keydown', function (e) { if (e.key === 'Escape' && top.classList.contains('open')) { set(false); button.focus(); } });
    top.querySelector('.top-nav').addEventListener('click', function (e) { if (e.target.closest('a')) set(false); });
  })();

  /* ---------- the status line: calls from the recorded session, in order ---------- */
  (function () {
    var el = $('ticker'); if (!el) return;
    var calls = [['game.seek', 'step 400', 'checksum 6dfd56a8'], ['world.get', 'hero.Transform', 'x 595, y 61'], ['input.set', 'move -1', 'player 0'], ['game.step', '30 steps', 'step 430'], ['frame.capture', '960 x 540', 'step 430'], ['game.seek', 'step 430', 'checksum 3c763589']], n = 0;
    var b = el.querySelector('b'), sp = el.querySelectorAll('span');
    window.setInterval(function () { if (reduced.matches || document.hidden) return; n = (n + 1) % calls.length; b.textContent = calls[n][0]; sp[2].textContent = calls[n][1]; sp[3].textContent = calls[n][2]; }, 3400);
  })();

  /* ---------- copy ---------- */
  var copy = $('copy-btn');
  if (copy) {
    copy.hidden = false;
    copy.addEventListener('click', function () {
      var say = $('copy-say'), done = function (w) { say.textContent = w; window.setTimeout(function () { say.textContent = ''; }, 1600); };
      var select = function () { var r = document.createRange(); r.selectNodeContents($('paste-text')); var s = window.getSelection(); s.removeAllRanges(); s.addRange(r); done('selected'); };
      if (navigator.clipboard && navigator.clipboard.writeText) navigator.clipboard.writeText(copy.getAttribute('data-copy')).then(function () { done('copied'); }, select); else select();
    });
  }

  /* ---------- the port command on each "Coming from" card: copied as the hero's line is ---------- */
  [].forEach.call(document.querySelectorAll('.port-copy'), function (b) {
    b.hidden = false;
    b.addEventListener('click', function () {
      var done = function () { b.classList.add('done'); window.setTimeout(function () { b.classList.remove('done'); }, 1400); };
      if (navigator.clipboard && navigator.clipboard.writeText) navigator.clipboard.writeText(b.getAttribute('data-copy')).then(done, function () {});
    });
  });

  /* ---------- tabs ---------- */
  function tabs(box, onShow, dwell) {
    var list = box.querySelector('[role=tablist]'), bs = [].filter.call(list.querySelectorAll('[role=tab]'), function (b) { return !b.hasAttribute('data-off'); });
    var cur = 0, timer = 0, auto = !!dwell && !reduced.matches, inView = false;
    function show(i, focus) {
      cur = (i + bs.length) % bs.length;
      bs.forEach(function (b, j) { var on = j === cur; b.setAttribute('aria-selected', on); b.tabIndex = on ? 0 : -1; $(b.getAttribute('aria-controls')).hidden = !on; });
      if (focus) bs[cur].focus();
      if (onShow) onShow(bs[cur].id, inView);
      arm();
    }
    function arm() { window.clearTimeout(timer); list.classList.toggle('auto', auto && inView); if (auto && inView) { var d = bs[cur].id === 't-fork' ? dwell * 2 : dwell; list.style.setProperty('--dwell', d + 'ms'); timer = window.setTimeout(function () { show(cur + 1); }, d); } }
    function stop() { auto = false; arm(); }
    bs.forEach(function (b, j) {
      b.addEventListener('click', function () { stop(); show(j); });
      b.addEventListener('keydown', function (e) { if (e.key === 'ArrowRight') { stop(); show(cur + 1, true); } else if (e.key === 'ArrowLeft') { stop(); show(cur - 1, true); } });
    });
    box.addEventListener('pointerdown', stop); box.addEventListener('focusin', function (e) { if (e.target.getAttribute('role') !== 'tab') stop(); });
    show(0);
    seen(box, function (v) { inView = v; if (onShow) onShow(bs[cur].id, v); arm(); }, 0.25);
    return { cur: function () { return bs[cur].id; } };
  }

  /* ---------- the unison wall and the fork ---------- */
  var FIRST = 180, COUNT = 600, FPS = 60, DUR = COUNT / FPS;
  var SUMS = '70d54e3fd559095807753b3ad7f512726db8cbac78611752e40cf15277b63ef14cfdff27829187c6e85975c25f421a0f2589ac0af5e3a9d317cfdb75cc7174a450c2b436a17ab25d429e9ff58192db914508dd05acd17eed6ec1177bc48c61118e4165343dc3d4d4bd068bb64591b25c85f5ebf87fa367bee530d2ed1d7be97b3a4f75643e3ee0d525a5eeea64cff1fb81416fa05898f677f5130026ef1d9c14183ee175385dd1632c234817b64d0b279cf6571a8558c351b9e888a229207de9d746265866a301362f54b6c0703bbe2e96262873d8325b6c1270db2ab75d2fa98bc3d911278ac168af1636f75e0e48a6ad03dc3ef9871287f106b0a589bec69e6f12c5feb65175e354b4873ff91dda8fcf10fe88012b8c52acded2926834471d04ae68006a22aa41044c7b71b9aabcfb79036626c9d6b5d424d3c28e7ba73943f73abc4740b1bea36549c886c571c6474e07a25d889b2ed0d51db4b2e4cc4614c03478c386becf7e0f75e1873c724b369aca8aa9ba84a28152f93995ddb4a6c704a4ff6247cde93afea19a44777cf76c8ebfd14168f44bcab923bada2c6ebfd7fab40ea4dbc188f44fd40a075dbdbb3c86f3e2fa8657b83a6831c60d4eb1c32464ff39ff98a30f1110a437af3cadef87c1ed7e365d98ccf26cedcb3f39fc8ff53b92049bf076c9896acd12d691b8dac47426b1903b3a1fef341b0f9f4a7e74ba81810345385fa2567eb248460ec6e08816a16dbb1572310851166c9ce38c3d72090a0aaa9df068390c84bcd52d86ad3cf196a4d076b542f2c0ef7de362f166a646ace09cb62e6dd4c97ae1d2e1991c5de20593b6c34ce3e78e90779b64613a4eb40f57a27875bde0367e3e4def82536f50b82cb39b271b3b646c3299776d2ce2d88d1149e5332966d5b4ad821eb9b695a946570e7ffa69b643a553b33cf93560a5a6e01ebb11965fef0c9e834a25d1123d5badb12cb3e1dca3e4cd616dc08adb95f4f182f8819adb8c4bf96820ec95bace97843b4f101735b6e87a2036951d45c2279d2e786c43bd2f9c1c61c02b7700f91c1841795ff3c1b672620eb275ba3bc1c3aa3f18d029b8fe28ef393b508c7b4388623cdbc9f9ece11c5874e04e8bf636e309d8cc5965411753787f386bc74e209248c205302b578d9e5b4a3e91d412e989de28f6de06130cde81ed6a5c837baa557f9b9f3ffe74b4f55e233165ca885b34584b7a3838c448642d4a831bb5437b5838ee51a7ff183c7161a4454246ad89ed0ed8b15a2c00658a579e98d04474c58df94169e06efbb7eb983bcbb9895ad555b4f37aa07044ddaccc3baae1af7712b4e056a863d01934289ccc8b0dcf593a6c2d318ae33ed41d50d228a7821013c6d539298178ae68499e0a7f395240a031b56aadc97aa06885b1611eb234533aa4d579c31a6baf91a7aa3d57c5dcd4641be84360006b4cf11b177e3c377ef51cd1ed92bcdc9a91f08b2d177ae65e0583fb5a2092e84f18ab100a0db62263abc839f489bf2c9a6f9abbae275c44e6b6fe473ec036216f7e40e984b97328e0a7073e72607752893af6014fe0cab9316c6ed0f05a318c9339a635c671bc4a6f3913ca8e0a541ac2162ee63f6af045dc1b4064b2ccaceb476dbf30490a3a3e14d5bcc456a301a0a420bb5d956bf6993cf0eadf04fdec3ce3bbccd2307d238089231afd3081d19eee0e03c75b0040df232902fcf3a07a87ca86b7bc872cab88d4728c12b9047da5ae9e2309dd38cb93f4c4104cb1227fb98617d40d4d6574613a50e7cdb9fadc9744fbccd3ff65823b1f14191e06dccc9e699a5d669269591de388d42f407384b49cab03a0b17731179854e002b2466a8e17a0f5857510c5099205e4305c50a493d027cf259dad989b90627f67fbc785e27543a25cbfea44e754788bada491bdfa91026aa827c31dfe534f04fa4a851ec1afb7fe9e37df40c75aca063614a2b7455b6b19c9dab1004070f31806b6d429ce35283585a9d677d7975fa8ee1fdad7db86d474c9e5a187d1179d8a7301b1280e8c84ae8c0afd6c53643c69f795bc80e3159bfe077b6bf6093285b881308db17fbc4ae105c0b2f32818cb3562ad3f2c362a7ae2f28082fb777b49c2dc76487319bb28384c307a8230f327b312477f4d5587996322bf8164069ff214c65ba71c70c1f5ed055eca59bada401435d59939cfab1ad8fcce2415c3bece35fa0887e1dbdc8010c2a8971076c0a2dd93607fb55e11fc821b0a0a88032c43158d258726c07819f27190043896f15d7bdab9a8f526e740a0b6cc33e25ca07aa54f0dcfc89894566308af297eeb264958bbe7bb96d603067f6505353f7079193c9901865e248855a74e41c4c67b50d0535c066f8005f0f4fc3f45b0934718c2de305d4bff36c0f7eef0cabc426eb8584efd5ab90653acddbbb6426d376f1c0beba35656ecee2b1d225f256531b7a91a391e997b3e2249ea7e061ac7e5de0025becf3e6f9ad39247011742241eb85f89c5915d78a10deb086c460c6374cb21661a8ca0f907c80e0cd6ff44413218f1028f293a6fe45ac1e9079b86b4120652b7bf6fa72c72058f91fa389b20c6e88725b1078a524e4dd97c41135bb11ce2c91b639050e6ac4006a8e56c124e979bf0df67443d1b4ca858f7d805fc5c4777eba626b6e84d7570677c9044bec21e44497353affea0b988f473191ae0104e6d70a7a30e3b1a7f67b5c42c52600841d44752f171e297ec27a275f6dd71e8c5149c829388dabd07bbfcb73ab8290ca4c63bbc1827d8cfb6d73ea2e6fbc710e0c45b29358001b5b32e1bbee3147c07584ab1aa6ae1c1c14693c54b81743b17e058f2b969427bb948d0596b6094720ab9a22bfe3bfde7b30369e5d84ce876e88442d19e4f9cda9350b80c15d4a8a61cbc384f81630167ad3affe9494fde8ea985ff2d38264e55981668cde0a395aa996e4930fd72dc93d962f1edad84cf9f3a9e999b1edec3ffc028024ab074a05af6dcddb79a8d3bd0263082f943bf8f0795b3100be011ee64467c6470244853be31cf4a8dcf44fa027ff58bf32c0c6da8611765d41a7179d4242f58fec4c90e4252ed94fb5ad78cb0a1d5f31210ff927a99f19cd3072d925b73f6a3f571c88744b7111e2577003bd215023e4f506733f78705adcd89d1a0acab0d4c9f416f5f2f9b451974b7e11c6fde1cc7082b187557049247a6e681d96713c133402848d665cf7d392f557c53d4c037d3361be512e0ca0e42510e00032a01557aa669f34984bc4225c1bd135e25d7e11e112da607ffb9e4f3dc7ea2824df61f52aada645e0ed0d0fbb413f7b66cc193b78577fe749f49bd32e331f6979b9caf1f7d152db753cd4d2de738b1d1d2be9247ab0dc1c1ea741170f7c8d140bc4e7be76c863ccd04500187a224b9dab10abb993d4d131c8c280d19647432a7a1dbac1de3f5a64f5aa9c2f88f0c86207517184be8b11cf2702da52f68806164c9fe3ebf7a0cedea529f965c5afd3bcd493a1e7ca9aa05d7e9a2ed3e23a0fde1508ae2e44ce6c8ecb3fcf0cc3df1fa62b02018df351d67168e0d11b258af726a80606f30c3f4e30ba29fca81093c6c4ab1b67fa488b60208d800789a07f5fdf737497c921a3de58e452a30a9cc7c4a7228f8ddb478179870fd93517a1154a4402339c48bb40cac6f8eeba30ce161075f1be5bd1be08182888366d613664e2dce4605f7810b79bc11d180c2e3fea7cfd714416b9ec19c9325cfa2c5c896d9618606444b2f763381313b7857f68cb387e62accad096a131cbd5e5c33dc70b67c7121d240c9c0b69e1dff64d7cdf19f76b182ebbfced4a0a64efb22e14f8e08a4d8fb6ec0523d622d4af6829421d70dba8ed418813b1213ffecfe2d9b135c6e9ecce69068e2d536675c4a425596d308e8599812f0ec8a3b1d4eeff5fc648f1f3ea5730eac0fc90c6116d84a9b93acd965b3fbfe1dcc2cd5277a66a39fd37a641cccd8559c247ce4d04c8470c333b82952ee88643687d32dc4a814558dbc61e7ffd3ba63778d266a0b342df839731d2925edbb871e2665893ef926638b2f0fb8c1d8b7f5bb960791736017cebbc461f77388c697a5604110a630dfaa8609b7711a4e017466f6b6fbdfe6d47656cfc759824688354701a038bc89d3fb5497977c7d7fe17d9f0ae2f9f1e503f1d6491a49603fa39a2e821133cdfd06aad335c08108e517da022eb793e4c78a25bcbce5e896a7b76bfa400f97db6528baa904d328f1ae861fee222e04d38f194ab405b904ebadd1df9f72af455cf793f18a306b22520a8c11afc8ae4c82627df8c784d236dd386b8ac0727984974b6f06f1fc6d36b72cb02d0c8b633ea7eff434a6f0f3d05c0d15f1d552982e32e49b2626a7047d6580c531d8c36033b5a06a11ede5f86b9ffb9803cc68c215279ee5d8b51856b2aa595ed7d9de41c671a7d945ecc63087c7843ea70d9971e5343ecb61afeb6f55ca5683fdb09be80a4d29e83883d94f4baf9ef3942c568c6c64369f1e0ce1f6f0d43a4e3bdc5b25c89abc580cd0d101284a8dd63c9ba9565021b558a70135a812a51032d6f9744e4ff6e81cd71e6304dd3c005f8050afbdca4abaf94e80c28b555b6b43244f8342df1cf9cf19ee7c5c97f6189f3116f8c7856b433a04cda85031595c63f9894d0ce6335b171f3a0cf4290c6617dbb5496085418383c6451b66e110f27c8b79342442dedfa945acacd80c01fa48e3cecf7440f0ccc30e7eaa322253aff880d40d5fe432dec171fe1c07915492dfc1ace83120bc4ac536b74a8a46710fc65d81b9a03a70df8900661bfe6ee8aca07c97126d69c43f74d73c822758255551cae11c7fe54da48c96c7b9fc9a7b8a240c176ded062d02795a2c45df9c6e99b9768dc99b162658d3fc43bf2ef020e1c7674ade755967a278bf167674ffa217e1168aaba2c662549ddec689174c3b630c7cec25813f916923ed1b8fed1562b6547b092bbb8114b563a10d12f2c41aa62324b9a3fd89d0b211d6eabde3978558e71533e2a6e69fdecd5531c32aa565e98a0bab4463afaccd24bd964a4f310b519e64bab286197e2ab51c32e65c549c26d426c1ec99c889b7ea58e745edf8e7f37816060ab80a675f2f77a8de52153ff684a38ee780e35dc140f396a063e195ca02c301e5a0a5e24778ac4fa24ed15b5f4cbedfe012c46b0ba13c14528231be81c3de516260dcabae718b392424976e719dcf0a286fc32b3d0efc2f595ef45f44a9e30db5a747721532ba2d47e59f82cdd49666a011f05820519e0e22f0d923add2e57b96beb1ad8ceb29114b9d33226e99dd395661ef1d9951b2cd9765ee6bb7f7bc174cf65c2bcadd8038c284360f80c551af124fbe1884cef9c7c39ce0e89c01e2152b87e2354efee4f74eb3cb42c1f17f1232f1b1f3ec71492f118a58645c2a77bf2c486a2920595909d98f0ac36de709041cac416a53dc54447ad9a32b00ad2cf24c426cbda105d2433a539957c51c377fa024ebfe4320678b8a06cd20fe8552c726c358a5a973bdae3a53e96054de849b8fbb4eef5c3f4b906ce94fe3629231eb6da6a8c335e70490e29f79158c856c680c4307ad020a59f4645e6dc96e41177d9ab4a6840646d74a563d4f9236ddb87ae03a91580f6bbd0c748be17325a812c0e6326a0195b6ee490bc64f8b96d3e845d04780019147b6ac8191ce1175a137b46afbb234cd0b26673edf810f0fd972a8522181f032dc07432072d19f0da1661b8a6fdbe64247f8ac39d2640dfbe1b4697d08d874bb4bdba982c86cc5b6ce4983dc4ebeb4ee50b380276804a9088af254f9c4582589361d45e1f1bffdf284edb7f36ddd71f561891aaaeea29242ce1acb5fe8ff6b362335429614d3edfe2fc8f44fe5adaee645506724039a8afcba84253b7e4e71ed0d7dca5dbeaf62842e89f8e9be7940e61305003fbf5ae2a4b9037f396709f2070b130452ac0ec0b96c965f87f363c4f9c02df576bb00acd08034f4e85ad225133dcb79ef9947cc88c989936ff298a8ecdb371c17cb0bee53daa23e25720c8161f24b2ce3eb476b8e2942f2de4d75385c88748864c41cac5059c3406f05cef044827ca8136c4a2d2f3d8ba616486d34a1eae56d8da4f7f3de16c0654c5da3ed1e1eb4a6a923ca37e69a78e0e60809805d6bac547399451af091b36184b5e80ec52015c95faa4e402fed07ff639bf4b3e894b2ed3d142b29ab01099475598e03a5c86bf86d50cdef0e5b05d07ad7605dc1d70300c904df4960c1ea30f974b36ac2f74443ba6197f2202992eb12c8f5c1df16f9f0d17b6870d84911960aa4b3bd4352ada2936d963e636bbe5f765ea19197532c8432f2e34ad7ebc04de8b4087f0104a06bd5b0d5c9a93d8cdfde65309cb1c77b7adf8a272740dfbc7edbb47907334a4e20d00d41cc1b16f9d1674901c6a4a4b32142797684fcb1d751c33806534322bfd3391ec8dace9855633a4664c2f6c880c3d79785c3e2ab205996f9662736dba1514fa8c7b0532e6fac8d2761c789267248699ff7d978db4db5e7e365b9039ce3b29b363a6c701899bca21cbe3763073694698f457b8a6d4a504518fe466a5582a46f3e4eeb6ce89666bffa82b50725abc16885cbe590fb5cb74b4baf9844ba610533dfb89d4440a5fb42b217d262021480c5a83b690334254506f6671c6d00dfafe8a63320aa77a074f6369d24800a73772dedb29896ee20ecb9cb1031ba3c794a307d4ef787b5f7e1ec22aaeaeaac0dc130cdd3e862f55785f34ef586e3afc71c59525438';
  var FORK_FIRST = 180, FORK_EVERY = 30, FORK_N = 20, FORK_COLS = 5, FORK_W = 384, FORK_H = 216;
  var FORK_SUMS = '043c8d37934917c178648dc471f76cd93c3df5567a67e03f80108ef136b5774acd0a93fdef9a847810c4c8973008f2e909e637b2c5143f7e739d83fe8a7054bfb2d61c3ad8953e549394810996ccaa365d33f881b3f3746a8a6704381b53d48eb8536e0ecee7d41088f228b4f01dd45741593178261876a9495acf7ff9b2221ce9a0fc1ed57fa4b85f3ea0792dade234c720b8aae9543060e08cccbb159258f4';
  var CROP = 0.07;  // the room's name and clock along the top of each frame are left out
  var wall = $('wall'), wc = $('wall-canvas'), v = $('wall-video'), fv = $('fork-video'), forkTile = $('forktile');
  var elStep = $('b-step'), elSum = $('b-sum'), elState = $('b-state'), readout = elState && elState.parentNode, forkBtn = $('fork-btn'), scrub = $('scrub');
  var wallOn = false, setWall = function () {};
  if (wall && wc.getContext) (function () {
    var ctx = wc.getContext('2d'), one = document.createElement('canvas'), octx = one.getContext('2d'); one.width = 640; one.height = 360;
    var t = (400 - FIRST) / FPS, lastStep = -1, dirty = true, ready = false, replay = 1, scrubbing = false, scrubTimer = 0, cols = 4, rows = 3, tw = 0, th = 0, msg = '';
    var fork = null, pick = mulberry32(7);
    function sumAt(s) { var i = (s - FIRST) * 16; return SUMS.slice(i, i + 16); }
    function stepNow() { return FIRST + Math.min(COUNT - 1, Math.max(0, Math.floor(t * FPS + 0.5))); }
    function layout() {
      cols = wall.clientWidth < 520 ? 2 : 4; rows = 12 / cols;
      wall.style.aspectRatio = (cols * 640) + ' / ' + Math.round(rows * 360 * (1 - CROP));
      var k = Math.min(window.devicePixelRatio || 1, 2), w = wall.clientWidth, h = w * rows * 360 * (1 - CROP) / (cols * 640);
      wc.width = Math.round(w * k); wc.height = Math.round(h * k); tw = w / cols; th = h / rows; dirty = true; place();
    }
    function drawAll() {
      var pw = wc.width / cols, ph = wc.height / rows, r, c, x, y, sy = 360 * CROP, sh = 360 - sy, n;
      ctx.fillStyle = '#06080c'; ctx.fillRect(0, 0, wc.width, wc.height);
      for (r = 0; r < rows; r++) for (c = 0; c < cols; c++) {
        x = Math.round(c * pw); y = Math.round(r * ph); n = r * cols + c;
        if (fork && fork.state !== 'armed' && fork.tile === n && fv.readyState >= 2)
          ctx.drawImage(fv, (fork.i % FORK_COLS) * FORK_W, Math.floor(fork.i / FORK_COLS) * FORK_H + FORK_H * CROP, FORK_W, FORK_H * (1 - CROP), x, y, Math.round((c + 1) * pw) - x - 2, Math.round((r + 1) * ph) - y - 2);
        else ctx.drawImage(one, 0, sy, 640, sh, x, y, Math.round((c + 1) * pw) - x - 2, Math.round((r + 1) * ph) - y - 2);
      }
    }
    function place() {
      if (!fork) return;
      var c = fork.tile % cols, r = Math.floor(fork.tile / cols);
      forkTile.style.left = Math.round(c * tw) + 'px'; forkTile.style.top = Math.round(r * th) + 'px';
      forkTile.style.width = Math.round(tw) + 'px'; forkTile.style.height = Math.round(th) + 'px';
      forkTile.classList.toggle('low', r === 0);
    }
    function say(s, isFork) { msg = s; readout.classList.toggle('fork', !!isFork && !!s); state(); }
    function state() { var s = msg || (reduced.matches ? 'recording, held still' : scrubbing ? 'scrubbing the recording' : 'recording, replay ' + replay); if (elState.textContent !== s) elState.textContent = s; }
    function doFork(tile) {
      if (fork) rewind(true);
      if (fv.preload !== 'auto') { fv.preload = 'auto'; fv.load(); }
      if (tile == null) tile = Math.floor(pick() * rows) * cols + Math.floor(pick() * cols);
      var s = stepNow(), i = Math.ceil((s - FORK_FIRST) / FORK_EVERY);
      if (reduced.matches) i = Math.max(0, i - 3);
      if (i >= FORK_N) i = 0;
      fork = { tile: tile, i: i, K: FORK_FIRST + i * FORK_EVERY, state: 'armed', wrap: FORK_FIRST + i * FORK_EVERY < s };
      forkTile.hidden = false; place();
      say('fork armed: new input after step ' + fork.K, true);
      forkBtn.textContent = 'Rewind'; forkBtn.classList.add('on');
      if (reduced.matches) startFork();
      dirty = true;
    }
    function startFork() {
      fork.state = 'on';
      var d = fork.K + 1, a = FORK_SUMS.slice(fork.i * 16, fork.i * 16 + 16);
      say('first difference: step ' + d + ', ' + a.slice(0, 8) + ' and not ' + sumAt(Math.min(d, FIRST + COUNT - 1)).slice(0, 8), true);
      try { fv.currentTime = reduced.matches ? 1.5 : 0; } catch (e) {}
      if (!reduced.matches) play(fv);
    }
    function rewind(quiet) {
      if (!fork) return;
      fork = null; fv.pause(); forkTile.hidden = true; forkBtn.textContent = 'Fork one screen'; forkBtn.classList.remove('on');
      if (quiet) say(''); else { say('rewound: twelve screens in step again', true); window.setTimeout(function () { if (!fork) say(''); }, 2400); }
      dirty = true;
    }
    fv.addEventListener('ended', function () { if (fork && fork.state === 'on') { fork.state = 'held'; window.setTimeout(function () { if (fork && fork.state === 'held') rewind(false); }, 1500); } });
    fv.addEventListener('seeked', function () { dirty = true; });
    v.addEventListener('loadeddata', function () { ready = true; try { v.currentTime = t; } catch (e) {} dirty = true; sync(); });
    v.addEventListener('seeked', function () { dirty = true; if (scrubbing && Math.abs(v.currentTime - t) > 0.03) v.currentTime = t; });
    function sync() {
      if (!ready) return;
      if (wallOn && !document.hidden && !reduced.matches && !scrubbing) { if (v.paused) play(v); } else if (!v.paused) v.pause();
    }
    setWall = function (on) {
      if (on === wallOn) return; wallOn = on;
      if (on && v.preload !== 'auto') { v.preload = 'auto'; v.load(); }
      if (!on && fork) rewind(true);
      if (on) { layout(); requestAnimationFrame(frame); }
      sync();
    };
    function frame() {
      if (!wallOn) return;
      requestAnimationFrame(frame);
      var prev = t;
      if (!scrubbing && ready && !v.paused && !v.seeking) { t = v.currentTime; if (t < prev - DUR / 2) { replay++; if (fork && fork.state === 'armed') fork.wrap = false; else if (fork) rewind(false); } }
      var s = stepNow();
      if (fork && fork.state === 'armed' && !fork.wrap && s >= fork.K && !reduced.matches) startFork();
      if (s !== lastStep || dirty || fork) {
        if (s !== lastStep) { elStep.textContent = ('000000' + s).slice(-6); elSum.textContent = sumAt(s); if (!scrubbing) scrub.value = s; }
        lastStep = s; state();
        if (ready && v.readyState >= 2) { octx.drawImage(v, 0, 0, 640, 360); drawAll(); }
        dirty = false;
      }
    }
    wall.addEventListener('click', function (e) {
      var r = wall.getBoundingClientRect(), tile = Math.min(rows - 1, Math.floor((e.clientY - r.top) / th)) * cols + Math.min(cols - 1, Math.floor((e.clientX - r.left) / tw));
      if (fork && fork.tile === tile) rewind(false); else doFork(tile);
    });
    forkBtn.hidden = false; $('scrub-wrap').hidden = false;
    forkBtn.addEventListener('click', function () { if (fork) rewind(false); else doFork(null); });
    scrub.addEventListener('input', function () {
      if (fork) rewind(true);
      scrubbing = true; if (!v.paused) v.pause();
      t = (parseInt(scrub.value, 10) - FIRST) / FPS;
      if (ready && !v.seeking) { try { v.currentTime = t; } catch (e) {} }
      window.clearTimeout(scrubTimer); scrubTimer = window.setTimeout(function () { scrubbing = false; sync(); }, 700);
    });
    document.addEventListener('visibilitychange', sync);
    window.addEventListener('resize', function () { if (wallOn) layout(); });
  })();

  if (rec && !liveOk) seen(rec, function (v) { setWall(v); }, 0.2);

  /* ---------- the hero: a film the engine drew, playing while it is on screen (its poster only, when motion is reduced) ---------- */
  (function () {
    var hero = $('top'); if (!hero) return;
    var films = [].slice.call(hero.querySelectorAll('video.film-v')), inView = true;
    function set() { var on = inView && !document.hidden && !reduced.matches; films.forEach(function (v) { if (on && v.offsetParent) { var p = v.play(); if (p && p.catch) p.catch(function () {}); } else v.pause(); }); }
    seen(hero, function (v) { inView = v; set(); }, 0.08);
    document.addEventListener('visibilitychange', set);
    if (reduced.addEventListener) reduced.addEventListener('change', set);
    set();
  })();

  /* ---------- the moon you move: Frozen Horizon running live (the engine's own web export, in a frame of its own) ----------
     The poster is the first paint. Once the page has loaded and the hero is in view, the scene is fetched and fades in
     over the poster when its first frames are drawn. The pointer anywhere over the hero (or a finger dragged on the scene)
     is handed to the game as its pointer; the game turns it into the moon's bearing and height, and the engine lights the
     scene from there. Paused off-screen and in a hidden tab. Reduced motion: the poster and a button. No WebGPU and no
     WebGL2: the recorded film instead. Built without MOONLIVE, only the film half is here: the poster, then the film the
     engine drew of the same scene, paused off-screen, and the poster alone when motion is reduced. */
  (function () {
    var box = $('moon'), hero = $('top'); if (!box || !hero) return;
    var go = $('moon-go'), say = $('moon-say'), frame = null, live = false, inView = true, started = false;
    function gl2() { try { return !!document.createElement('canvas').getContext('webgl2'); } catch (e) { return false; } }
    function film() {
      // A reader who asked to save data, or on a slow line, keeps the poster.
      var line = navigator.connection; if (line && (line.saveData || /(^|-)(2g|3g)$/.test(line.effectiveType || ''))) return;
      var v = document.createElement('video'); v.className = 'film-v'; v.muted = true; v.loop = true; v.playsInline = true; v.setAttribute('aria-hidden', 'true');
      v.src = box.getAttribute('data-film'); box.appendChild(v); var p = v.play(); if (p && p.catch) p.catch(function () {});
    }
    function start() {
      if (started) return; started = true; if (go) go.hidden = true;
      if (!box.getAttribute('data-frame') || (!navigator.gpu && !gl2())) { film(); return; }
    }
    function pause() {
      var v = box.querySelector('video'); if (v) { if (inView && !document.hidden) { var p = v.play(); if (p && p.catch) p.catch(function () {}); } else v.pause(); }
    }
    seen(hero, function (v) { inView = v; pause(); }, 0.05);
    document.addEventListener('visibilitychange', pause);
    if (reduced.matches) { if (go) { go.hidden = false; go.addEventListener('click', start); } return; }   // with no live scene there is no button: the poster stays
    function soon() { (window.requestIdleCallback || function (f) { setTimeout(f, 200); })(start); }
    if (document.readyState === 'complete') soon(); else window.addEventListener('load', soon);
  })();

  /* ---------- a change, landing: the ask, then the run as recorded beside the run with the change, then the proof ----------
     Both films are the engine's frames of one recorded run from the same step; the right one has a line more in its script.
     They start together, so a frame at the left and the right is the same step. In view only; still with reduced motion. */
  var chg = $('chg');
  if (chg) (function () {
    var a = chg.querySelector('.chg-a'), b = chg.querySelector('.chg-b'), text = chg.querySelector('.chg-text');
    var full = text.getAttribute('data-text'), timers = [], seen = false, running = false;
    function later(f, ms) { timers.push(setTimeout(f, ms)); }
    function stopAll() { timers.forEach(clearTimeout); timers = []; a.pause(); b.pause(); running = false; }
    function stage(n) { chg.dataset.stage = n; }
    function cycle() {
      stopAll(); running = true;
      stage('ask'); a.currentTime = 0; b.currentTime = 0; text.textContent = '';
      for (var i = 1; i <= full.length; i++) (function (i) { later(function () { text.textContent = full.slice(0, i); }, 500 + i * 55); })(i);
      later(function () {
        stage('split');
        var pa = a.play(), pb = b.play(); if (pa && pa.catch) pa.catch(function () {}); if (pb && pb.catch) pb.catch(function () {});
      }, 500 + full.length * 55 + 1100);
    }
    a.addEventListener('ended', function () { if (!running) return; stage('proved'); later(cycle, 4200); });
    if (reduced.matches) { stage('proved'); return; }
    new IntersectionObserver(function (e) {
      if (e[0].isIntersecting) { a.preload = b.preload = 'auto'; if (!seen) { seen = true; cycle(); } else if (!running) cycle(); }
      else stopAll();
    }, { threshold: 0.35 }).observe(chg);
  })();

  /* ---------- the test: one recorded run played twice, as recorded and with one number changed, cut at a line ----------
     The range is the line (a drag, a tap, the arrow keys). Both films are the engine's frames of steps 2821 to 2938 at
     half speed, thirty steps a second, started together, so the left and the right are always the same step; the step is
     marked on the line under them, which is SPAN steps long from ZERO. In view only; the stills (the last step) with
     reduced motion. */
  var proof = document.querySelector('.proof-frame');
  if (proof) (function () {
    var range = proof.querySelector('.cmp-range');
    range.addEventListener('input', function () { proof.style.setProperty('--at', range.value + '%'); });
    if (reduced.matches || !('IntersectionObserver' in window)) return;
    var films = [].slice.call(proof.querySelectorAll('video')), v = films[0], step = document.querySelector('.proof-step'), said = step.querySelector('b'), at = document.querySelector('.proof .fork-at'), first = document.querySelector('.proof-first');
    var ZERO = 2812, SPAN = 140, FROM = 2821, FIRST = 2881, LAST = 2938, near = 0, timer = 0, on = false, ready = 0;
    function show(s) { var x = (s - ZERO) / SPAN; said.textContent = s; step.style.left = (x * 100).toFixed(1) + '%'; step.classList.toggle('near', Math.abs(s - FIRST) < near); at.setAttribute('d', 'M' + Math.round(x * 1000) + ' 8V40'); }
    function tick() { if (!on || v.paused) return; show(Math.min(LAST, FROM + Math.floor(v.currentTime * 30))); requestAnimationFrame(tick); }
    // The moving step's word is hidden while it would print over the first one's: the steps the two words need, by this screen's width.
    function go() { near = SPAN * (first.offsetWidth + 10) / first.parentNode.clientWidth; window.clearTimeout(timer); films.forEach(function (f) { f.pause(); try { f.currentTime = 0; } catch (e) {} }); if (ready === films.length) show(FROM); timer = window.setTimeout(function () { films.forEach(play); }, 900); }
    films.forEach(function (f) { f.addEventListener('loadeddata', function () { if (++ready === films.length) { proof.classList.add('moving'); show(FROM); } }); });
    v.addEventListener('playing', function () { requestAnimationFrame(tick); });
    v.addEventListener('ended', function () { show(LAST); if (on) timer = window.setTimeout(go, 2600); });
    seen(proof, function (vis) {
      if (vis && !on) { on = true; films.forEach(function (f) { if (f.preload !== 'auto') { f.preload = 'auto'; f.load(); } }); go(); }
      else if (!vis && on) { on = false; window.clearTimeout(timer); films.forEach(function (f) { f.pause(); }); }
    }, 0.35);
  })();

  /* ---------- What it can do: each film plays while it is on screen, and rests when it is not ---------- */
  var cans = document.querySelectorAll('.can-media video');
  if (cans.length && !reduced.matches && 'IntersectionObserver' in window) {
    var seenCan = new IntersectionObserver(function (es) {
      es.forEach(function (e) {
        var v = e.target;
        if (e.isIntersecting) { v.preload = 'auto'; var p = v.play(); if (p && p.catch) p.catch(function () {}); } else v.pause();
      });
    }, { threshold: 0.35 });
    cans.forEach(function (v) { seenCan.observe(v); });
  }

  /* ---------- the two viewers ---------- */
  var live = $('live-video');
  var viewer = $('viewer');
  if (viewer) tabs(viewer, function (id, inView) {
    if (live) { if (id === 't-change' && inView && !reduced.matches) play(live); else live.pause(); if (reduced.matches) live.controls = true; }
  }, 9000);
  var gamesv = $('gamesv');
  if (gamesv) tabs(gamesv, function (id, inView) {
    [].forEach.call(gamesv.querySelectorAll('video'), function (vid) { var on = inView && !vid.parentNode.hidden && !reduced.matches; if (on) play(vid); else vid.pause(); if (reduced.matches) vid.controls = true; });
  });

  /* ---------- inventory ---------- */
  var inv = $('inv');
  if (inv) {
    var name = $('card-name'), what = $('card-what'), was = null;
    var showChip = function (c) { if (was) was.classList.remove('on'); was = c; c.classList.add('on'); name.textContent = c.textContent; what.textContent = c.getAttribute('data-what'); };
    inv.addEventListener('pointerover', function (e) { if (e.target.classList.contains('chip')) showChip(e.target); });
    inv.addEventListener('focusin', function (e) { if (e.target.classList.contains('chip')) showChip(e.target); });
    inv.addEventListener('click', function (e) { if (e.target.classList.contains('chip')) showChip(e.target); });
    // one stop for the Tab key in the whole list; the arrow keys, Home and End move inside it
    var chips = [].slice.call(inv.querySelectorAll('.chip'));
    chips.forEach(function (c, i) { c.tabIndex = i ? -1 : 0; });
    inv.addEventListener('focusin', function (e) { if (e.target.classList.contains('chip')) chips.forEach(function (c) { c.tabIndex = c === e.target ? 0 : -1; }); });
    inv.addEventListener('keydown', function (e) {
      var i = chips.indexOf(e.target), j = i;
      if (i < 0) return;
      if (e.key === 'ArrowDown' || e.key === 'ArrowRight') j = i + 1; else if (e.key === 'ArrowUp' || e.key === 'ArrowLeft') j = i - 1; else if (e.key === 'Home') j = 0; else if (e.key === 'End') j = chips.length - 1; else return;
      e.preventDefault(); chips[Math.max(0, Math.min(chips.length - 1, j))].focus();
    });
  }
})();
