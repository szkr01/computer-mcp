import {spawn,spawnSync} from 'node:child_process';
import {mkdtemp,readFile,writeFile,rm} from 'node:fs/promises';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import assert from 'node:assert/strict';
const profile=await mkdtemp(join(tmpdir(),'computer-mcp-ui-'));
const chrome=join(process.env.ProgramFiles,'Google','Chrome','Application','chrome.exe');
const url='http://127.0.0.1:18766/';
const child=spawn(chrome,['--headless=new','--disable-gpu','--no-first-run','--no-default-browser-check','--remote-debugging-port=0','--user-data-dir='+profile,'--window-size=1400,900',url],{stdio:'ignore',windowsHide:true});
let ws;
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
async function eventually(fn,timeout=12000){
  const stop=Date.now()+timeout;
  while(Date.now()<stop){try{const val=await fn();if(val)return val}catch{}await sleep(150)}
  throw new Error('Timed out waiting for browser');
}
try{
  const port=await eventually(async()=>parseInt((await readFile(join(profile,'DevToolsActivePort'),'utf8')).split('\n')[0],10));
  const target=await eventually(async()=>(await (await fetch('http://127.0.0.1:'+port+'/json/list')).json()).find(t=>t.type==='page'&&t.url===url));
  ws=new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((res,rej)=>{ws.onopen=res;ws.onerror=rej});
  let seq=0;const pending=new Map();
  ws.onmessage=e=>{const x=JSON.parse(e.data);if(x.id&&pending.has(x.id)){const [resolve,reject]=pending.get(x.id);pending.delete(x.id);x.error?reject(Error(JSON.stringify(x.error))):resolve(x.result)}};
  const cdp=(method,params={})=>new Promise((resolve,reject)=>{const id=++seq;pending.set(id,[resolve,reject]);ws.send(JSON.stringify({id,method,params}))});
  const js=async expression=>(await cdp('Runtime.evaluate',{expression,returnByValue:true,awaitPromise:true})).result.value;
  await eventually(()=>js("document.getElementById('connection-state')?.textContent==='Live' && document.querySelectorAll('#dashboard-metrics .cm-dash-kpi').length===4"));
  await eventually(()=>js("document.querySelector('#dashboard-chart svg') && document.querySelector('#dash-health .cm-dash-ring') && document.querySelector('#dash-tools table')"));
  const dashShot=await cdp('Page.captureScreenshot',{format:'png'});await writeFile(join(tmpdir(),'computer-mcp-dashboard.png'),Buffer.from(dashShot.data,'base64'));
  await js("document.querySelector('[data-nav=activity]').click()");
  const rows=await eventually(()=>js("document.querySelectorAll('#activity-rows [data-eventid]').length"));
  await eventually(()=>js("document.querySelectorAll('#timeline-lanes .cm-event-mark').length>0"));
  assert.ok(await js("document.querySelector('#timeline-lanes .cm-event-svg').getBoundingClientRect().height>=60"));
  await js("document.getElementById('timeline-elapsed').click()");
  assert.ok(await js("document.getElementById('timeline-elapsed').getAttribute('aria-pressed')==='true' && document.querySelectorAll('#timeline-lanes .cm-event-mark').length>0"));
  await js("document.getElementById('timeline-order').click()");
  await js("Array.from(document.querySelectorAll('#activity-rows [data-eventid]')).find(x=>x.textContent.includes('initialize'))?.click()");
  await eventually(()=>js("document.querySelector('#detail-body .cm-readable')?.textContent.length>0"));
  await js("document.querySelector('[data-detailtab=request]').click()");
  assert.ok(await js("document.querySelectorAll('#detail-body .cm-j-key').length>0"));
  const imageRow=await js("Array.from(document.querySelectorAll('#activity-rows [data-eventid]')).find(x=>x.textContent.includes('history-preview-'))?.dataset.eventid");
  if(imageRow){
    const point=await js("(()=>{const e=document.querySelector('[data-event=\""+imageRow+"\"]');e.scrollIntoView({block:'nearest',inline:'nearest'});const r=e.getBoundingClientRect();return {x:r.x+r.width/2,y:r.y+r.height/2}})()");
    await cdp('Input.dispatchMouseEvent',{type:'mousePressed',button:'left',clickCount:1,...point});
    await cdp('Input.dispatchMouseEvent',{type:'mouseReleased',button:'left',clickCount:1,...point});
    await eventually(()=>js("document.querySelector('#detail-body .cm-image')?.naturalWidth>0"));
    assert.ok(await js("document.querySelector('#detail-body .cm-path-text') && !document.querySelector('#detail-body .cm-readable')"));
    await js("document.querySelector('#detail-body .cm-image').click()");
    assert.ok(await js("!document.getElementById('lightbox').hidden"));
    await js("document.getElementById('close-image').click()");
    const p=await js("(()=>{const r=document.getElementById('timeline-lanes').getBoundingClientRect();return {x:r.right-140,y:r.top+40}})()");
    const initial=await js("document.getElementById('count').textContent+'|'+document.getElementById('range').value+'|'+document.getElementById('page-label').textContent");
    await cdp('Input.dispatchMouseEvent',{type:'mousePressed',button:'left',clickCount:1,...p});
    await cdp('Input.dispatchMouseEvent',{type:'mouseMoved',button:'left',buttons:1,x:p.x+90,y:p.y});
    await cdp('Input.dispatchMouseEvent',{type:'mouseReleased',button:'left',clickCount:1,x:p.x+90,y:p.y});
    await eventually(()=>js("document.querySelectorAll('.cm-event-mark[data-highlighted=true]').length>0 && document.querySelectorAll('#activity-rows [data-highlighted=true]').length>0"));
    assert.equal(await js("document.getElementById('count').textContent+'|'+document.getElementById('range').value+'|'+document.getElementById('page-label').textContent"),initial);
    await js("document.getElementById('clear-range').click()");
    assert.equal(await js("document.querySelectorAll('.cm-event-mark[data-highlighted=true],#activity-rows [data-highlighted=true]').length"),0);
  }
  await js("document.querySelector('[data-nav=calendar]').click()");
  await eventually(()=>js("document.querySelectorAll('.cm-cal .cm-day').length>=28"));
  await js("document.querySelector('[data-nav=statistics]').click()");
  await eventually(()=>js("document.querySelectorAll('#stats-metrics .cm-metric').length===4"));
  await js("document.querySelector('[data-nav=tools]').click()");
  const count=await eventually(()=>js("document.querySelectorAll('#tool-list .cm-switch').length"));
  assert.equal(count,25);
  await js("document.querySelector('[data-nav=instructions]').click()");
  assert.ok(await js("document.getElementById('instructions').value.length>0"));
  await js("document.querySelector('[data-nav=processes]').click()");
  await eventually(()=>js("document.getElementById('process-list').children.length>0"));
  await js("document.querySelector('[data-nav=connection]').click()");
  assert.ok(await js("document.getElementById('mcp-url').textContent.endsWith('/mcp')"));
  assert.ok(await js("document.getElementById('password').textContent.startsWith('•')"));
  await js("document.querySelector('[data-nav=activity]').click(); document.getElementById('range').value='fit'; document.getElementById('range').dispatchEvent(new Event('change'));");
  await sleep(300);
  const shot=await cdp('Page.captureScreenshot',{format:'png'});
  const output=join(tmpdir(),'computer-mcp-ui.png');
  await writeFile(output,Buffer.from(shot.data,'base64'));
  console.log('PASS: browser rendered '+rows+' actual events, '+count+' tool toggles, dashboard, trace, calendar, statistics and settings, hidden passphrase');
  console.log('Screenshot: '+output);
}finally{
  if(ws)ws.close();
  spawnSync('taskkill.exe',['/PID',String(child.pid),'/T','/F'],{windowsHide:true,stdio:'ignore'});
  await sleep(500);
  await rm(profile,{recursive:true,force:true}).catch(()=>{});
}