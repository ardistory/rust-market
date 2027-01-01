// Probe the biquote SignalR hub: direct WebSocket connect (no negotiate), handshake, subscribe.
const RS = String.fromCharCode(0x1e);
const base = 'https://biquote.io';

const ws = new WebSocket(`${base.replace(/^http/, 'ws')}/hubs/tick`);
let stage = 0;
let ticks = 0;

ws.onopen = () => {
  console.log('OPEN');
  ws.send(JSON.stringify({ protocol: 'json', version: 1 }) + RS);
  stage = 1;
};
ws.onmessage = (e) => {
  const s = String(e.data);
  console.log('MSG', s.slice(0, 240).replace(RS, '<RS>'));
  if (stage === 1 && s === '{}' + RS) {
    ws.send(JSON.stringify({ type: 1, target: 'Subscribe', arguments: [['BTCUSD', 'GBPUSD']] }) + RS);
    stage = 2;
  } else if (stage === 2 && s.includes('ReceiveTick')) {
    ticks++;
    if (ticks >= 4) {
      ws.send(JSON.stringify({ type: 1, target: 'GetLatestTick', arguments: ['EURUSD'], invocationId: '1' }) + RS);
    }
    if (ticks >= 8) { console.log('TICKS_OK', ticks); process.exit(0); }
  }
};
ws.onerror = (e) => console.log('ERR', e.message || String(e));
setTimeout(() => { console.log('TIMEOUT ticks=', ticks); process.exit(1); }, 12000);
