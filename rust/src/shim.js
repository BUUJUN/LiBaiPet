(function () {
  var handlers = { command: [], input: [], chase: [], mimic: [] };
  function emit(list, a, b) { list.forEach(function (f) { try { f(a, b); } catch (e) { console.error(e); } }); }
  function send(obj) { try { window.ipc.postMessage(JSON.stringify(obj)); } catch (e) {} }

  window.petAPI = {
    desktop: true,
    setOver: function (v) { send({ cmd: 'over', v: !!v }); },
    rect: function (r) { send({ cmd: 'rect', v: r }); },
    drag: function (v) { send({ cmd: 'drag', v: !!v }); },
    menu: function () { send({ cmd: 'menu' }); },
    quit: function () { send({ cmd: 'quit' }); },
    syncScale: function (v) { send({ cmd: 'scale', v: v }); },
    syncSkin: function (v) { send({ cmd: 'skin', v: v }); },
    onCommand: function (cb) { handlers.command.push(cb); },
    onInput: function (cb) { handlers.input.push(cb); },
    onChase: function (cb) { handlers.chase.push(cb); },
    onMimic: function (cb) { handlers.mimic.push(cb); }
  };

  window.__petEmit = function (name, payload) {
    if (name === 'command') emit(handlers.command, payload);
    else if (name === 'input') emit(handlers.input, payload.kind, payload.data);
    else if (name === 'chase') emit(handlers.chase, payload);
    else if (name === 'mimic') emit(handlers.mimic, payload);
  };
})();
