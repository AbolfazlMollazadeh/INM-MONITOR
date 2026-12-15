"use strict";
const $=s=>document.querySelector(s);
let fa=localStorage.lang==="fa",theme=localStorage.theme||"system",page=0,data,series="cpu.busy_bp";
const t=(a,b)=>fa?b:a;
const labels=()=>t("Overview|Network|Infrastructure|Restrictions|VPN panels|Capacity|Monitoring nodes|External sources|Incidents|Telegram|Settings|System logs|Sponsorship|Status pages","نمای کلی|شبکه|زیرساخت|محدودیت‌ها|پنل‌ها|ظرفیت|گره‌های پایش|منابع بیرونی|رخدادها|تلگرام|تنظیمات|گزارش سیستم|حمایت مالی|صفحه وضعیت").split("|");
const prefixes=["","network.","","diagnosis.","panel.","capacity.","agent.","external."];
const units={"cpu.busy_bp":["CPU","پردازنده"],"memory.used_bp":["Memory","حافظه"],"root.used_bp":["Root disk","دیسک اصلی"],"swap.used_bp":["Swap","حافظه مبادله"]};
const date=n=>n?new Date(n*1000).toLocaleString(fa?"fa-IR":"en-GB"):t("Unavailable","ناموجود");
function el(parent,tag,text="",cls=""){const n=document.createElement(tag);n.textContent=text;n.className=cls;parent.append(n);return n}
function button(parent,label,fn){const n=el(parent,"button",label);n.onclick=fn;return n}
function locale(){
 document.documentElement.lang=fa?"fa":"en";document.documentElement.dir=fa?"rtl":"ltr";
 document.documentElement.dataset.theme=theme==="system"?(matchMedia("(prefers-color-scheme: dark)").matches?"dark":"light"):theme;
 $("#theme").textContent=({light:t("Light","روشن"),dark:t("Dark","تیره"),system:t("System","سیستم")})[theme];
 $("#lang").textContent=t("فارسی","English");$("#logout").textContent=t("Sign out","خروج");
 $("#roleLabel").textContent=t("Role","نقش");$("#role").options[0].text=t("Administrator","مدیر");$("#role").options[1].text=t("Viewer","بیننده");
 $("#passwordLabel").textContent=t("Password","گذرواژه");$("#submit").textContent=t("Sign in","ورود");$("#refresh").textContent=t("Refresh","تازه‌سازی");
 const nav=$("nav");nav.replaceChildren();labels().forEach((label,i)=>icon(button(nav,label,()=>{page=i;render()}),i));
 render();
}
function chart(section,rows,key){
 const canvas=el(section,"canvas");canvas.dir="ltr";canvas.setAttribute("aria-label",key);
 const width=canvas.clientWidth,height=210,ctx=canvas.getContext("2d");
 canvas.width=width*2;canvas.height=height*2;ctx.scale(2,2);
 const style=getComputedStyle(document.documentElement);
 const values=rows.map(r=>r[1][key]).filter(Number.isFinite);
 if(!values.length){canvas.remove();el(section,"p",t("No valid samples","نمونه معتبر وجود ندارد"));return}
 const max=key.endsWith("_bp")?Math.max(500,Math.ceil(Math.max(...values)/500)*500):Math.max(...values,1);
 const first=rows[0][0],last=rows.at(-1)[0],span=Math.max(1,last-first);
 ctx.font="12px system-ui";ctx.fillStyle=style.getPropertyValue("--sub");
 for(let i=0;i<5;i++){let y=16+i*39;ctx.strokeStyle=style.getPropertyValue("--line");ctx.beginPath();ctx.moveTo(62,y);ctx.lineTo(width,y);ctx.stroke();ctx.fillText(format(key,max*(1-i/4)),0,y+4)}
 ctx.fillText(new Date(first*1000).toLocaleTimeString(),60,201);
 if(width>300)ctx.fillText(new Date(last*1000).toLocaleTimeString(),width-94,201);
 ctx.strokeStyle=ctx.fillStyle=style.getPropertyValue("--accent");ctx.lineWidth=2.4;
 let prev;
 for(const [at,v] of rows){
 const n=v[key];if(!Number.isFinite(n)){prev=null;continue}
 const x=63+(width-68)*(at-first)/span,y=172-156*n/max;
 if(prev&&at-prev.at<61){ctx.beginPath();ctx.moveTo(prev.x,prev.y);ctx.lineTo(x,y);ctx.stroke()}
 ctx.beginPath();ctx.arc(x,y,2.4,0,Math.PI*2);ctx.fill();prev={at,x,y};
 }
}
function format(k,v){if(!Number.isFinite(v))return "—";return k.endsWith("_bp")?(v/100).toFixed(1)+"%":v.toLocaleString("en",{maximumFractionDigits:2})}
const shown=new Set();
function placement(parent,ad,place){
 if(!ad)return;
 const box=el(parent,"aside");
 el(box,"small",t("Sponsored","حامی مالی"));
 const a=el(box,"a",ad.name);a.href=ad.url;a.target="_blank";a.rel="noopener noreferrer sponsored";
 for(const field of ["logo","banner"])if(ad[field]){const img=el(a,"img");img.src=ad[field];img.alt="";img.className=field}
 el(box,"div",ad.description);
 if(data&&ad.id){
 const count=click=>fetch("/count",{method:"POST",headers:{"Content-Type":"application/json","X-CSRF":data.csrf},body:JSON.stringify({place,id:ad.id,click}),keepalive:true});
 if(!shown.has(place+":"+ad.id)){shown.add(place+":"+ad.id);count(false)}
 a.onclick=()=>count(true);
 }
}
function editor(parent,path,fields,defaults={}){
 const form=el(parent,"form","","editor");
 for(const [key,en,fr,type="text",initial=""] of fields){
  const label=el(form,"label",t(en,fr));
  const field=el(label,Array.isArray(type)?"select":"input");
  field.name=key;
  if(Array.isArray(type))for(const choice of type)el(field,"option",choice).value=choice;
  else field.type=type;
  if(type==="checkbox")field.checked=Boolean(defaults[key]??initial);
  else field.value=defaults[key]??(Array.isArray(type)?type[0]:initial);
 }
 el(form,"button",t("Save","ذخیره"),"primary");
 form.onsubmit=e=>{
  e.preventDefault();const obj={};
  for(const field of form.elements)if(field.name)obj[field.name]=field.type==="checkbox"?field.checked:field.type==="number"?field.valueAsNumber:field.value;
  request(path,obj);
 };
 return form
}
function editAd(s){
 const cfg=data.campaigns;
 editor(s,"campaign",[["enabled","Enable sponsorship","فعال","checkbox"],["statistics","Count impressions and clicks","شمارش نمایش و کلیک","checkbox"],["interval","Rotation seconds","چرخش (ثانیه)","number"]],cfg);
 const fields=[["id","ID","شناسه"],["name","Sponsor","حامی"],["url","HTTPS destination","پیوند امن","url"],["description","Description","توضیحات"],["logo","Local logo PNG","نشان محلی PNG"],["banner","Local banner PNG","بنر محلی PNG"],["placements","Placements, comma separated","مکان‌ها با ویرگول انگلیسی","text","dashboard"],["priority","Priority","اولویت","number",1],["start","Start (Unix)","شروع یونیکس","number",data.now],["end","End (Unix)","پایان یونیکس","number",data.now+86400],["enabled","Active","فعال","checkbox"]];
 for(const item of cfg.items){
 const d=el(s,"details");el(d,"summary",item.name);editor(d,"campaign",fields,item);
 button(d,t("Remove","حذف"),()=>{if(confirm(t("Remove campaign?","حذف شود؟")))request("campaign",{id:item.id,remove:true})});
 }
 const d=el(s,"details");el(d,"summary",t("Add sponsor","افزودن حامی"));editor(d,"campaign",fields);
}
function editStatus(s){
 const fields=[["id","Public slug","شناسه عمومی"],["title","Title","عنوان"],["description","Description","توضیحات"],["component","Component label","نام عمومی سرویس"],["rule","Internal rule ID (private)","شناسه خصوصی قاعده"],["language","Language","زبان",["en","fa"]],["theme","Theme","پوسته",["light","dark"]],["logo","Local PNG","تصویر محلی"],["notice","Maintenance notice","اعلام تعمیرات"],["contact","Contact label","راه ارتباطی"],["state","Status","وضعیت",["auto","operational","degraded","partial","major","maintenance","unknown"]],["timeline","Show history","نمایش تاریخچه","checkbox"],["sponsors","Allow sponsorship","اجازه تبلیغ","checkbox"],["enabled","Publish publicly","انتشار عمومی","checkbox"]];
 el(s,"p",t("Use public names only. Publication allows access without signing in. Never enter private data.","فقط نام عمومی بنویسید. صفحه منتشرشده بدون ورود در دسترس است."));
 for(const item of data.pages.items){
 const d=el(s,"details");el(d,"summary",item.title);
 if(item.enabled){const a=el(d,"a","/status/"+item.id);a.href="/status/"+item.id;a.target="_blank";a.rel="noopener"}
 editor(d,"status",fields,item);
 button(d,t("Remove","حذف"),()=>{if(confirm(t("Remove page?","حذف صفحه؟")))request("status",{id:item.id,remove:true})});
 }
 const d=el(s,"details");el(d,"summary",t("Add status page","افزودن صفحه"));editor(d,"status",fields);
}
function configure(section){
 const c=data.controls;
 if(!c)return;
 if(page===1||page===8){
 const network=page===1;
 const s=section(network?t("Network configuration","تنظیمات شبکه"):t("Alert policies","قواعد هشدار"));
 const d=el(s,"details");el(d,"summary",t("Edit and validate configuration","ویرایش و اعتبارسنجی"));
 el(d,"p",network?t("For approved targets only. Enable network = true in alert policies for automatic checks.","فقط مقصدهای مجاز. برای بررسی خودکار network = true را در قواعد هشدار فعال کنید."):t("Use basis points for resource usage. 8000 equals 80%. Enable panel = true only after a successful panel test.","برای منابع مقدار ۸۰۰۰ یعنی ۸۰ درصد. پس از آزمایش موفق پنل، panel = true را فعال کنید."));
 const text=el(d,"textarea");text.dir="ltr";text.value=network?c.targets:c.rules;
 button(d,t("Validate and save","بررسی و ذخیره"),()=>request(network?"targets":"rules",{text:text.value}));
 }
 if(page===4){
 const s=section(t("Read-only connection","اتصال فقط‌خواندنی"));
 el(s,"p",c.linked?t("Verified at setup. Token held in memory until restart.","هنگام تنظیم تأیید شد. توکن فقط تا راه‌اندازی مجدد در حافظه است."):t("Supply a restricted token. Testing sends one HTTPS GET. Save only after success.","توکن فقط‌خواندنی بدهید. یک درخواست امن ارسال و فقط پس از موفقیت ذخیره می‌شود."));
 if(c.panel){el(s,"pre",c.panel);button(s,t("Disconnect","قطع اتصال"),()=>request("panel",{remove:true}))}
 const d=el(s,"details");el(d,"summary",t("Test and save panel","آزمایش و ذخیره پنل"));
 editor(d,"panel",[["adapter","Reader","خواننده",["marzban-0.8.4","pasarguard-5.6.0","marzneshin-0.1.0","remnawave-3.4.11","3x-ui-3.12.0","s-ui-1.6.11","aggregate-v1"]],["host","TLS hostname","نام میزبان"],["ip","Pinned IP","آی‌پی ثابت"],["port","Port","درگاه","number",443],["path","Generic aggregate path","مسیر منبع عمومی"],["allow_private","Authorize private destination","اجازه مقصد خصوصی","checkbox"],["token","Token (memory only)","توکن فقط در حافظه","password"]]);
 }
 if(page===6&&data.mode==="central"){
 const s=section(t("Revoke node certificate","لغو گواهی گره"));
 el(s,"p",t("Enroll from the central terminal with inm-monitor invite and enroll. Keep the CA key offline.","ثبت از ترمینال مرکزی با invite و enroll انجام می‌شود. کلید مرجع را آفلاین نگه دارید."));
 const field=el(s,"input");field.placeholder=t("Node ID","شناسه گره");
 button(s,t("Revoke and remove","لغو و حذف"),()=>{if(confirm(t("Revoke this node?","حذف گره؟")))request("revoke",{id:field.value})})
 }
 if(page===9){
 const s=section(t("Private bot","ربات خصوصی"));
 el(s,"p",t("One private administrator. Verify the current IP of api.telegram.org independently. Bot token is saved in a private file.","یک مدیر خصوصی. آی‌پی فعلی api.telegram.org را بررسی کنید. توکن در فایل خصوصی ذخیره می‌شود."));
 editor(s,"bot",[["ip","Telegram API IP","نشانی آی‌پی"],["chat","Private administrator ID","شناسه مدیر"],["token","Bot token","توکن ربات","password"],["mode","Notification style","نوع پیام",["professional","toxic","custom"]],["template","Custom text {state} {value}","متن دلخواه {state} {value}"],["daily","Daily summary","خلاصه روزانه","checkbox"],["milestones","Stability milestones","پایداری","checkbox"]]);
 if(data.telegram){
 button(s,t("Queue test message","پیام آزمایشی"),()=>request("bot-test",{}));
 button(s,t("Disconnect bot","قطع اتصال ربات"),()=>{if(confirm(t("Remove bot settings?","حذف ربات؟")))request("bot",{remove:true})})
 }
 }
}
const paths=["M3 3h7v7H3z M14 3h7v7h-7z M3 14h7v7H3z M14 14h7v7h-7z","M2 12h5l3-8 4 16 3-8h5","M3 4h18v6H3zM3 14h18v6H3zM7 7h1M7 17h1","M12 3l8 3v6q0 6-8 10-8-4-8-10V6zM9 12l2 2 4-5","M4 10h16v11H4zM8 10V7a4 4 0 0 1 8 0v3M12 14v3","M4 20v-6m5 6V7m5 13V4m5 16v-9","M9 3h6v5H9zM3 16h6v5H3zM15 16h6v5h-6zM12 8v4H6v4m6-4h6v4","M4 9v4a5 5 0 0 0 10 0V9zM7 9V4m4 5V4m-2 14v3h10v-4","M4 17h16l-2-3V9a6 6 0 0 0-12 0v5zM10 21h4","M3 11l18-8-4 18-6-5-3 3v-6l9-7","M4 6h16M4 12h16M4 18h16M8 4v4m8 2v4m-6 2v4","M5 3h14v18H5zM8 7h8M8 11h8M8 15h5","M3 6h18v13H3zM3 10h18M6 15h4","M2 12a10 10 0 1 0 20 0 10 10 0 1 0-20 0M2 12h20M12 2q-9 10 0 20 9-10 0-20"];
function icon(n,i){
 const ns="http://www.w3.org/2000/svg",svg=document.createElementNS(ns,"svg"),p=document.createElementNS(ns,"path");
 svg.setAttribute("viewBox","0 0 24 24");svg.setAttribute("aria-hidden","true");p.setAttribute("d",paths[i]);svg.append(p);n.prepend(svg);
}
function localized(text){
 if(!fa)return text;
 return ({"warning":"هشدار","critical":"بحرانی","recovered":"بازیابی","disk":"دیسک","memory":"حافظه","cpu":"پردازنده","standalone":"محلی","central":"مرکزی","admin":"مدیر","viewer":"بیننده","Check sustained usage, configured limit and source health":"مصرف مداوم، آستانه و سلامت منبع را بررسی کنید","Check source freshness and collector availability":"تازگی داده و دسترسی گردآورنده را بررسی کنید","Confirm continued coverage":"تداوم پایش را تأیید کنید","Compare independent targets and local connectivity":"مقصدهای مستقل و اتصال محلی را مقایسه کنید","sample":"نمونه‌گیری","delivery_error":"خطای تحویل","collection_error":"خطای گردآوری","request_error":"خطای درخواست","ack":"تأیید","silence":"سکوت"})[text]||text
}
function render(){
 if(!data)return;
 const view=$("#view");view.replaceChildren();
 $("#title").textContent=labels()[page];
 [...$("nav").children].forEach((n,i)=>n.classList.toggle("active",i===page));
 const stale=!data.at||Math.abs(Date.now()/1000-data.at)>65;
 $("#fresh").textContent=(stale?t("Stale or unavailable","کهنه یا ناموجود"):t("Latest sample","آخرین نمونه"))+" · "+date(data.at)+" · "+localized(data.mode);
 $("#fresh").className=stale?"warning":"";
 $("nav aside")?.remove();placement($("nav"),data.sponsors.sidebar,"sidebar");
 if(page===0)placement(view,data.sponsors.dashboard,"dashboard");
 const values=data.history.at(-1)?.[1]||{};
 const section=title=>{const s=el(view,"section");el(s,"h2",title);return s};
 const line=(s,k,v)=>{const r=el(s,"div","","line");el(r,"code",k);el(r,"code",v);return r};
 const empty=s=>el(s,"p",t("No observations yet. Check local configuration and source availability.","هنوز داده‌ای نیست. تنظیمات و دسترسی منبع را بررسی کنید."));
 if(page===0){if(!Object.hasOwn(units,series))series="cpu.busy_bp";
 const grid=el(view,"div","","grid");
 for(const [k,l] of Object.entries(units)){const card=el(grid,"article");card.classList.toggle("selected",series===k);el(card,"small",t(...l));el(card,"b",format(k,values[k]));const bar=el(card,"progress");bar.max=10000;if(Number.isFinite(values[k]))bar.value=values[k];else bar.hidden=true;button(card,t("Trend","روند"),()=>{series=k;render()})}
 const s=section(t(...units[series])+" · "+t("Usage","مصرف"));el(s,"small",data.history.length+" "+t("samples · 30s interval","نمونه · فاصله ۳۰ ثانیه"));chart(s,data.history,series);
 }
 if(page>0&&page<8){
 const s=section(labels()[page]);
 const keys=Object.keys(values).filter(k=>page===2?!prefixes.filter(Boolean).some(p=>k.startsWith(p)):k.startsWith(prefixes[page]));
 if(!keys.length)empty(s);
 if(keys.length){const selector=el(s,"select");for(const k of keys)el(selector,"option",k).value=k;
 if(!keys.includes(series))series=keys[0];selector.value=series;selector.onchange=()=>{series=selector.value;render()};
 chart(s,data.history,series);for(const k of keys)line(s,k,format(k,values[k]))}
 }
 if(page===0||page===8){
 const s=section(t("Incident activity","فعالیت رخدادها"));
 for(const [id,track] of Object.entries(data.tracks)){
 if(!track.level)continue;
 const r=line(s,localized(id),track.level===2?t("Critical","بحرانی"):t("Warning","هشدار"));r.classList.add("warning");
 if(data.role==="admin"){if(!track.ack)button(r,t("Acknowledge","تأیید"),()=>request("ack",{id}));if(track.silence<data.now)button(r,t("Mute 1h","سکوت یک ساعت"),()=>request("silence",{id}))}
 }
 if(!data.events.length)el(s,"p",t("No recorded transitions","تغییری ثبت نشده است"));
 for(const e of data.events.slice(page===0?-5:-50).reverse()){line(s,e.metric+" · "+localized(e.state),format(e.metric,e.value)+" · "+date(e.at));el(s,"small",localized(e.recommendation))}
 line(s,t("Webhook queued / lost","صف وب‌هوک / ازدست‌رفته"),data.queued+" / "+data.lost)
 }
 if(page===9)el(section("Telegram"),"p",data.telegram?t("Configuration present. Check delivery with inm-monitor telegram status.","تنظیمات موجود است. وضعیت تحویل را با inm-monitor telegram status ببینید."):t("No telegram.toml configured.","تلگرام تنظیم نشده است."));
 if(page===10){const s=section(labels()[10]);line(s,t("Database","پایگاه داده"),data.storage+" B");line(s,t("Role","نقش"),localized(data.role));line(s,t("Sample history","تاریخچه نمونه‌ها"),data.history.length);line(s,t("Refresh interval","فاصله به‌روزرسانی"),"30 s")}
 if(page===13){const s=section(labels()[13]);if(data.pages)editStatus(s);else empty(s)}
 if(page===12){const s=section(labels()[12]);if(data.campaigns)editAd(s);for(const [id,shows,clicks] of data.stats)line(s,id,shows+" "+t("impressions","نمایش")+" · "+clicks+" "+t("clicks","کلیک"))}
 configure(section);
 placement(view,data.sponsors.footer,"footer");
 if(page===11){const s=section(labels()[11]);if(!data.logs.length)empty(s);for(const [at,log] of [...data.logs].reverse())line(s,localized(log),date(at))}
}
async function request(path="api",body){
 try{
 $("#loading").hidden=false;const res=await fetch("/"+path,body?{method:"POST",headers:{"Content-Type":"application/json","X-CSRF":data?.csrf||""},body:JSON.stringify(body)}:{});
 if(res.status===401||path==="logout"&&res.ok){data=null;page=0;series="cpu.busy_bp";$("#view").replaceChildren();$("#shell").hidden=$("#logout").hidden=true;$("#login").hidden=false;if(path!=="login")return}
 if(!res.ok)throw Error();
 $("#error").hidden=true;
 if(path!=="api"){if(!["login","logout"].includes(path)){const note=$("#notice");note.textContent=t("Operation completed","عملیات انجام شد");note.hidden=false;setTimeout(()=>note.hidden=true,3200)}return request()}
 data=await res.json();$("#login").hidden=true;$("#shell").hidden=$("#logout").hidden=false;render();
 }catch{const e=$("#error");e.hidden=false;e.textContent=t("Request failed. Check credentials, source and service. Displayed data may be stale.","درخواست ناموفق بود. اطلاعات ورود و سرویس را بررسی کنید. داده‌ها ممکن است کهنه باشند.");}finally{$("#loading").hidden=true}
}
$("#login").onsubmit=e=>{e.preventDefault();request("login",{role:$("#role").value,password:$("#password").value});$("#password").value=""};
$("#logout").onclick=()=>request("logout",{});$("#refresh").onclick=()=>request();
$("#lang").onclick=()=>{fa=!fa;localStorage.lang=fa?"fa":"en";locale()};
$("#theme").onclick=()=>{theme=localStorage.theme=({system:"dark",dark:"light",light:"system"})[theme];locale()};
matchMedia("(prefers-color-scheme: dark)").onchange=locale;
window.onresize=()=>{if(!$(".editor")&&!$("details[open]"))render()};locale();request();setInterval(()=>{if(data&&!document.hidden&&!$(".editor")&&!$("details[open]"))request()},30000);

fetch("/placement").then(r=>r.json()).then(ad=>placement($("#login"),ad,"login"));
