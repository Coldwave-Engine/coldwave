  // Sound, on a page whose game has sounds (other pages carry none of this). The
  // engine tells the page what the game asked to be heard, one line each
  // ("sound", what to do, the numbers, then the name, with tabs between), and the page
  // plays it with the browser's own audio from the sound files it fetched. WAV files
  // are decoded by the browser. Ogg Vorbis files are not, because not every browser
  // can and no two decode alike: the engine decodes them and hands over the samples.
  //
  // A browser plays nothing until the person has pressed a key, clicked or touched.
  // The first of those unlocks sound: the files are decoded then. A sound asked for
  // before that is dropped; the music asked for last starts when sound is ready; the
  // master volume, the music's own, the sounds' own, whether everything is one channel
  // and whether the music is held are remembered.
  //
  // What is heard is what the desktop's mixer makes (frost_audio's mixer.rs), gain for
  // gain: a volume that changes at once is eased by EASE, and held music plays on for
  // FADE while it eases out, as there.
  //
  //   ?mute        no sound at all: no audio is opened, so nothing a script asks for is
  //                heard and nothing can turn it on; the page is opened again without
  //                it to be heard (an editor that shows the page from elsewhere)
  //   ?gesture=1   for checks: make a key press of the page's own before the game
  //                starts, and wait until the sounds are decoded
  //   ?tape=5,15   for checks, with hold and report: see `tape` below
  var audio = frost.audio = { here: {}, state: "locked", decoded: 0, started: [], told: [], buffers: {}, filling: {}, given: [], voices: [], loops: new Map(), cross: null, master: 1, effects: 1, level: 1, mono: false, fade: null, paused: false, wanted: null, music: null };
  var sounds = __SOUNDS__;
  var EASE = 0.00103122, FADE = 455 / 48000;
  // When a request takes hold: now, or for a check the time it is given for.
  var given = null;
  function now() { return given === null ? audio.context.currentTime : given; }
  // The gains everything goes through: the master's, and before it the music's own,
  // its volume and fades, or the one of the sounds played once.
  function wire(context) {
    audio.context = context;
    audio.out = context.createGain();
    audio.out.gain.value = audio.muted ? 0 : audio.master;
    audio.out.connect(context.destination);
    audio.once = context.createGain();
    audio.once.gain.value = audio.effects;
    audio.once.connect(audio.out);
    audio.bus = context.createGain();
    audio.bus.gain.value = audio.level;
    audio.bus.connect(audio.out);
    audio.fold = null;
    if (audio.mono) fold(1);
  }
  // One channel, as the desktop's mixer has it: after the master's gain each side is
  // itself and the other, by gains that ease from 1 and 0 to a half each, which is the
  // mean of the two. The nodes are made when a game first asks, at `much` of the way
  // there (0: as mixed), so a game that never asks is heard through the nodes it was.
  function fold(much) {
    var context = audio.context, split = context.createChannelSplitter(2), both = context.createChannelMerger(2);
    // One channel is made two first: both sides of it are the same.
    audio.out.channelCount = 2;
    audio.out.channelCountMode = "explicit";
    audio.out.disconnect();
    audio.out.connect(split);
    audio.fold = [0, 1, 2, 3].map(function (at) {
      var one = context.createGain(), other = at >> 1;
      one.gain.value = other ? much / 2 : 1 - much / 2;
      split.connect(one, (at & 1) ^ other);
      one.connect(both, 0, at & 1);
      return one.gain;
    });
    both.connect(context.destination);
  }
  // The page's mute (its M and its controls) holds the master's gain at nothing; the game's
  // own volume is kept beneath it, and comes back with the sound.
  audio.mute = function (on) {
    audio.muted = on;
    if (audio.out) audio.out.gain.setTargetAtTime(on ? 0 : audio.master, now(), EASE);
  };
  // The browser's audio, opened as the page loads: opening it holds the page for some 70 ms
  // (Chrome on macOS), which the first press would have been. It makes no sound, and nothing
  // is done with it, until that press.
  var Context = window.AudioContext || window.webkitAudioContext;
  var soundOut = Context && !options.has("mute") ? new Context() : null;
  function unlock() {
    if (options.has("mute")) { audio.state = "muted"; return; }
    if (audio.context) {
      if (audio.context.state === "suspended") audio.context.resume();
      return;
    }
    if (!soundOut) { audio.state = "none"; return; }
    wire(soundOut);
    soundOut.resume();
    audio.state = "decoding";
    // A file fetched while the game plays is decoded once the engine took it in ("here").
    var here = sounds.filter(function (name) { return !waited[name] || audio.here[name]; });
    audio.ready = Promise.all(here.map(decode)).then(function () {
      audio.state = "ready";
      if (!audio.paused) begin();
      audio.loops.forEach(beginLoop);
    });
  }
  ["keydown", "pointerdown", "touchend"].forEach(function (kind) { window.addEventListener(kind, unlock); });
  // Decodes the sound `name` with the browser's audio: a WAV file. An Ogg file is the
  // engine's to decode, and one the page does not have yet is decoded when it arrives.
  function decode(name) {
    return fileOf(name).then(function (file) {
      // "OggS": the engine's to decode.
      if (!file || new Uint32Array(file.slice(0, 4))[0] === 0x5367674f) return null;
      return new Promise(function (done) {
        // Decoding takes the bytes away, and the engine is handed the same file: a copy.
        audio.context.decodeAudioData(file.slice(0), function (buffer) {
          audio.buffers[name] = buffer;
          audio.decoded += 1;
          done();
        }, done);
      });
    });
  }
  // A sound whose file arrived while the game plays (docs/design/web-loading.md): the
  // music asked for while it was on its way, or a loop of it, starts now it is here.
  function came() {
    if (audio.state !== "ready") return;
    if (!audio.music && !audio.paused) begin();
    audio.loops.forEach(beginLoop);
  }

  // Starts a sound, from `offset` seconds into it, through a gain of its own into
  // `into`. With a `pan` that is not 0 it is to one side: the left is heard at
  // min(1, 1 - pan) and the right at min(1, 1 + pan), as the desktop's mixer has it,
  // which the browser's own panner does not.
  function start(name, volume, pitch, into, offset, pan, looped) {
    var context = audio.context, source = context.createBufferSource();
    source.buffer = audio.buffers[name];
    source.playbackRate.value = pitch;
    source.loop = !!looped;
    var sides = [];
    var gain = context.createGain();
    gain.gain.value = volume;
    source.connect(gain);
    if (pan || looped) {
      // One channel is made two first: both sides of it are the same.
      gain.channelCount = 2;
      gain.channelCountMode = "explicit";
      var split = context.createChannelSplitter(2), both = context.createChannelMerger(2);
      gain.connect(split);
      [1 - pan, 1 + pan].forEach(function (much, side) {
        var one = context.createGain();
        one.gain.value = Math.min(1, Math.max(0, much));
        sides.push(one.gain);
        split.connect(one, side);
        one.connect(both, 0, side);
      });
      both.connect(into);
    } else gain.connect(into);
    source.start(now(), offset);
    return { source: source, input: gain, gain: gain.gain, sides: sides };
  }
  // Starts the wanted track where it stands, once sound is ready: at its start, or
  // eased in at the moment it was held at. Its way out is two gains: its own, which a
  // hold eases, and one for a stop that fades.
  function begin() {
    var wanted = audio.wanted;
    if (!wanted || !audio.context || !audio.buffers[wanted[0]]) return;
    var out = audio.context.createGain();
    out.connect(audio.bus);
    var transition = audio.context.createGain();
    transition.connect(out);
    var music = audio.music = start(wanted[0], wanted[2] ? 0 : wanted[1], 1, transition, wanted[2], 0, true);
    music.crossGain = transition.gain;
    music.source.loop = true;
    music.out = out.gain;
    // Where the context's clock stood at the track's first moment.
    music.began = now() - wanted[2];
    if (wanted[2]) music.gain.setTargetAtTime(wanted[1], now(), EASE);
  }
  // Lets go of the track that plays: it eases out and is stopped, and `audio.wanted`
  // is told where it stood then.
  function drop() {
    var music = audio.music;
    audio.music = null;
    if (!music) return;
    var end = now() + FADE;
    music.gain.setTargetAtTime(0, now(), EASE);
    music.source.stop(end);
    if (audio.wanted) audio.wanted[2] = (end - music.began) % music.source.buffer.duration;
  }
  // The music's own volume at a time: where its last fade has brought it.
  function level(time) {
    var fade = audio.fade;
    if (!fade || time >= fade[3]) return audio.level;
    return fade[0] + (audio.level - fade[0]) * (time - fade[2]) / (fade[3] - fade[2]);
  }
  // The engine hands over a part of a sound it decoded: `count` numbers at `at` in its
  // memory, the channels of each moment side by side, good only until this returns.
  // `about` is "pcm", the rate, the channels, the sound's length in moments, the
  // moment this part starts at, and the name.
  frost.given = function (about, at, count) {
    var part = about.split("\t");
    // A muted page keeps no samples: nothing is to be heard.
    if (part[0] !== "pcm" || options.has("mute")) return;
    var channels = Number(part[2]), total = Number(part[3]), from = Number(part[4]), name = part[5];
    if (from === 0) {
      audio.filling[name] = { hash: 2166136261, buffer: new AudioBuffer({ length: total, numberOfChannels: channels, sampleRate: Number(part[1]) }) };
    }
    var filling = audio.filling[name];
    var memory = playerHeap().buffer, numbers = new Float32Array(memory, at, count), bits = new Uint32Array(memory, at, count);
    // For checks: FNV-1a over the numbers' bits, which a test of the engine's knows too.
    for (var i = 0; i < count; i += 1) filling.hash = Math.imul(filling.hash ^ bits[i], 16777619) >>> 0;
    for (var channel = 0; channel < channels; channel += 1) {
      var one = new Float32Array(count / channels);
      for (var moment = 0; moment < one.length; moment += 1) one[moment] = numbers[moment * channels + channel];
      filling.buffer.copyToChannel(one, channel, from);
    }
    if (from + count / channels < total) return;
    if (!audio.buffers[name]) audio.decoded += 1;
    audio.buffers[name] = filling.buffer;
    audio.given.push("given " + name + " " + total + " " + ("0000000" + filling.hash.toString(16)).slice(-8));
    delete audio.filling[name];
    audio.loops.forEach(beginLoop);
    came();
  };
  // Persistent effects are kept while the browser is locked, including changes.
  function beginLoop(loop) {
    if (loop.voice || !audio.context || !audio.buffers[loop.name]) return;
    loop.voice = start(loop.name, loop.gain, loop.pitch, audio.once, loop.offset % audio.buffers[loop.name].duration, loop.pan, true);
    loop.began = now();
    loop.voice.gain.setTargetAtTime(loop.volume, now(), EASE);
    ends(loop, loop.began, loop.pitch);
  }
  // A loop with `times` ends by itself: its source, started at `at`, is stopped at the
  // moment the last of its times through ends at `pitch` (a change of pitch
  // starts another source and works this out again), and then the loop is let go.
  function ends(loop, at, pitch) {
    if (!loop.times) return;
    var source = loop.voice.source, duration = source.buffer.duration;
    source.stop(at + (loop.times * duration - loop.offset % duration) / pitch);
    source.onended = function () {
      if (loop.voice && loop.voice.source === source && audio.loops.get(loop.id) === loop) audio.loops.delete(loop.id);
    };
  }
  function stopLoop(id) {
    var loop = audio.loops.get(id);
    if (loop && loop.voice) loop.voice.source.stop(now());
    audio.loops.delete(id);
  }
  function clearCross() {
    if (audio.cross) audio.cross.source.stop(now());
    audio.cross = null;
  }
  // Does what one line of the engine's asks.
  function tell(line) {
    var part = line.split("\t"), music = audio.music;
    if (part[0] !== "sound") return;
    audio.told.push(line);
    // A WAV file fetched while the game plays, taken in by the engine: the page's copy is
    // the file exported, and decoded now (before the first press, by the press).
    if (part[1] === "here") {
      audio.here[part[2]] = true;
      if (audio.context) decode(part[2]).then(came);
    }
    if (part[1] === "loop") {
      var id = part[2];
      stopLoop(id);
      if (audio.loops.size === 32) stopLoop(audio.loops.keys().next().value);
      var loop = { id: id, name: part[9], volume: Number(part[3]), pitch: Math.fround(Number(part[4])), pan: Number(part[5]), offset: Number(part[6]), gain: Number(part[7]), times: Number(part[8]), voice: null };
      audio.loops.set(id, loop);
      beginLoop(loop);
    }
    if (part[1] === "setloop") {
      var loop = audio.loops.get(part[2]);
      if (loop) {
        if (part[3] !== "") {
          loop.volume = Number(part[3]);
          if (loop.voice) loop.voice.gain.setTargetAtTime(loop.volume, now(), EASE);
          else loop.gain = loop.volume;
        }
        if (part[4] !== "") {
          var pitch = Math.fround(Number(part[4]));
          if (loop.voice && pitch !== loop.pitch) {
            // playbackRate is k-rate: automation waits for a 128-frame boundary,
            // accumulating phase error at every game step (800 frames). Starting
            // and stopping sources is sample-timed instead. Keep the gain graph,
            // and integrate the old pitch up to this exact instant, never rounding
            // the stored position to a sample or a render block.
            var at = now(), old = loop.voice.source, buffer = old.buffer;
            var played = loop.offset + (at - loop.began) * loop.pitch;
            // Each time through it finished is one of its times gone, the last never.
            if (loop.times) loop.times = Math.max(1, loop.times - Math.floor(played / buffer.duration));
            loop.offset = played % buffer.duration;
            loop.began = at;
            old.stop(at);
            var source = audio.context.createBufferSource();
            source.buffer = buffer;
            source.loop = true;
            source.playbackRate.value = pitch;
            source.connect(loop.voice.input);
            source.start(at, loop.offset);
            loop.voice.source = source;
            ends(loop, at, pitch);
          }
          loop.pitch = pitch;
        }
        if (part[5] !== "") {
          loop.pan = Number(part[5]);
          if (loop.voice) loop.voice.sides.forEach(function (gain, side) {
            gain.setValueAtTime(Math.min(1, Math.max(0, side ? 1 + loop.pan : 1 - loop.pan)), now());
          });
        }
      }
    }
    if (part[1] === "stoploop") stopLoop(part[2]);
    if (part[1] === "stoploops") Array.from(audio.loops.keys()).forEach(stopLoop);
    if (part[1] === "crossfade") {
      clearCross();
      var seconds = Number(part[3]);
      if (music) {
        var from = music.transition ? Math.max(0, Math.min(1, (now() - music.transition[0]) / music.transition[1])) : 1;
        if (music.stopping) from *= Math.max(0, 1 - (now() - music.stopping[0]) / music.stopping[1]);
        music.out.cancelScheduledValues(now());
        music.out.setValueAtTime(1, now());
        music.crossGain.cancelScheduledValues(now());
        music.crossGain.setValueAtTime(from, now());
        music.crossGain.linearRampToValueAtTime(0, now() + seconds);
        music.source.stop(now() + seconds);
        audio.cross = music;
      }
      audio.music = null;
      audio.wanted = [part[4], Number(part[2]), 0];
      audio.paused = false;
      begin();
      if (audio.music) {
        audio.music.crossGain.setValueAtTime(0, now());
        audio.music.crossGain.linearRampToValueAtTime(1, now() + seconds);
        audio.music.transition = [now(), seconds];
      }
    }
    if (part[1] === "play" && audio.context && audio.buffers[part[5]]) {
      var volume = Number(part[2]), at = now();
      // As on a desktop: at most 4 of one sound and 32 in all are heard. One more takes
      // the place of the quietest of them, the oldest of those as quiet, which is
      // eased out. A sound of no volume is not one.
      if (volume > 0) {
        var heard = audio.voices = audio.voices.filter(function (voice) { return voice.end > at; });
        var alike = heard.filter(function (voice) { return voice.name === part[5]; });
        var among = alike.length >= 4 ? alike : heard.length >= 32 ? heard : [];
        var out = among.reduce(function (first, second) { return second.volume < first.volume ? second : first; }, among[0]);
        if (out) {
          out.gain.setTargetAtTime(0, at, EASE);
          out.source.stop(at + FADE);
          out.end = 0;
        }
        var voice = start(part[5], volume, Number(part[3]), audio.once, 0, Number(part[4]));
        voice.name = part[5];
        voice.volume = volume;
        voice.end = at + voice.source.buffer.duration / Number(part[3]);
        heard.push(voice);
      }
      audio.started.push("play " + part[5] + " " + part[2] + " " + part[3] + (Number(part[4]) ? " " + part[4] : ""));
    }
    if (part[1] === "music") {
      clearCross();
      audio.wanted = null;
      drop();
      // From its start, and starting a track lets go of a hold.
      audio.wanted = [part[3], Number(part[2]), 0];
      audio.paused = false;
      begin();
      if (audio.music) audio.started.push("music " + part[3] + " " + part[2] + " 1");
    }
    if (part[1] === "stop") {
      var over = Number(part[2]);
      if (!(over > 0)) clearCross();
      audio.wanted = null;
      if (audio.context) audio.started.push("stop " + part[2]);
      // Over a time, the track fades evenly to nothing and is stopped then; a track
      // that is fading so already goes on as it was.
      if (music && over > 0) {
        if (!music.leaving) {
          music.out.setValueAtTime(1, now());
          music.out.linearRampToValueAtTime(0, now() + over);
          music.source.stop(now() + over);
          music.leaving = true;
          music.stopping = [now(), over];
        }
      } else drop();
    }
    if (part[1] === "volume") {
      audio.master = Number(part[2]);
      if (audio.out) audio.out.gain.setTargetAtTime(audio.muted ? 0 : audio.master, now(), EASE);
    }
    if (part[1] === "effects") {
      audio.effects = Number(part[2]);
      if (audio.once) {
        audio.once.gain.setTargetAtTime(audio.effects, now(), EASE);
        audio.started.push("effects " + part[2]);
      }
    }
    if (part[1] === "mono") {
      audio.mono = part[2] === "1";
      if (audio.context) {
        if (!audio.fold) fold(0);
        audio.fold.forEach(function (gain, at) {
          gain.setTargetAtTime(audio.mono ? 0.5 : 1 - (at >> 1), now(), EASE);
        });
        audio.started.push("mono " + part[2]);
      }
    }
    // A buffer source cannot be held and let go: the track is stopped where it stands
    // and another is started from there. Held while it fades to a stop, it stops.
    if (part[1] === "pause") {
      clearCross();
      if (music) {
        music.crossGain.cancelScheduledValues(now());
        music.crossGain.setValueAtTime(1, now());
      }
      audio.paused = true;
      if (music) audio.started.push("pause");
      drop();
    }
    if (part[1] === "resume") {
      if (audio.paused && !audio.music) begin();
      audio.paused = false;
      if (audio.music && audio.music !== music) audio.started.push("resume");
    }
    // The music's own gain moves evenly to its level; at once is a few milliseconds,
    // which hides the click.
    if (part[1] === "fade") {
      var to = Number(part[2]);
      if (audio.bus) {
        var from = level(now()), end = now() + Math.max(Number(part[3]), 0.005), gain = audio.bus.gain;
        audio.fade = [from, to, now(), end];
        gain.cancelScheduledValues(now());
        gain.setValueAtTime(from, now());
        gain.linearRampToValueAtTime(to, end);
        audio.started.push("fade " + part[2] + " " + part[3]);
      }
      audio.level = to;
    }
  }
  // Takes what the engine has to tell and does it.
  frost.told = function () {
    if (frost.started) Module["ccall"]("player_told", "string", [], []).split("\n").forEach(tell);
  };
  (function each() { frost.told(); requestAnimationFrame(each); })();
  // For checks (?tape=5,15,...): what the game asked for so far, heard again with no
  // device, each request at the start of the step the list gives for it (800 moments a
  // step at 48,000 a second, as `frost run --wav` puts them), through the code above. The
  // samples are posted to the report path, left and right of each moment as 32-bit
  // floats. The page's own sound is given up for it.
  function tape(steps) {
    var asked = audio.told;
    audio.told = [];
    audio.master = audio.effects = audio.level = 1;
    audio.mono = false;
    audio.fade = audio.music = audio.wanted = null;
    audio.voices = [];
    audio.loops = new Map();
    audio.cross = null;
    audio.paused = false;
    wire(new OfflineAudioContext(2, 800 * Number(options.get("hold")), 48000));
    asked.forEach(function (line, at) {
      given = Math.max(0, steps[at] - 1) / 60;
      tell(line);
    });
    given = null;
    audio.context.startRendering().then(function (heard) {
      var left = heard.getChannelData(0), right = heard.getChannelData(1), both = new Float32Array(2 * left.length);
      for (var at = 0; at < left.length; at += 1) { both[2 * at] = left[at]; both[2 * at + 1] = right[at]; }
      fetch(options.get("report"), { method: "POST", body: both, headers: { "X-Frost-Backend": "tape" } });
    });
  }
  // For checks: what sound did, beside the held picture.
  frost.heard = function () {
    frost.told();
    var context = audio.context ? audio.context.state : "no context";
    var said = encodeURIComponent([audio.state, context, audio.decoded + " decoded"].concat(audio.started, audio.given).join("\n"));
    if (options.has("tape")) tape(options.get("tape").split(","));
    return said;
  };
  if (options.has("gesture")) {
    window.dispatchEvent(new KeyboardEvent("keydown", { code: "KeyG" }));
    await audio.ready;
  }
