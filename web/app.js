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
 const nav=$("nav");nav.replaceChildren();labels().forEach((label,i)=>button(nav,label,()=>{page=i;render()}));
 render();
}
function chart(section,rows,key){
 const canvas=el(section,"canvas");canvas.dir="ltr";canvas.setAttribute("aria-label",key);
 const width=canvas.clientWidth,height=210,ctx=canvas.getContext("2d");
 canvas.width=width*2;canvas.height=height*2;ctx.scale(2,2);
 const style=getComputedStyle(document.documentElement);
 const values=rows.map(r=>r[1][key]).filter(Number.isFinite);
 if(!values.length){canvas.remove();return}
 const max=key.endsWith("_bp")?10000:Math.max(...values,1);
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
  else field.value=defaults[key]??initial;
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
function render(){
 if(!data)return;
 const view=$("#view");view.replaceChildren();
 $("#title").textContent=labels()[page];
 [...$("nav").children].forEach((n,i)=>n.classList.toggle("active",i===page));
 const stale=!data.at||Math.abs(Date.now()/1000-data.at)>65;
 $("#fresh").textContent=(stale?t("Stale or unavailable","کهنه یا ناموجود"):t("Latest sample","آخرین نمونه"))+" · "+date(data.at)+" · "+data.mode;
 $("#fresh").className=stale?"warning":"";
 $("nav aside")?.remove();placement($("nav"),data.sponsors.sidebar,"sidebar");
 if(page===0)placement(view,data.sponsors.dashboard,"dashboard");
 const values=data.history.at(-1)?.[1]||{};
 const section=title=>{const s=el(view,"section");el(s,"h2",title);return s};
 const line=(s,k,v)=>{const r=el(s,"div","","line");el(r,"code",k);el(r,"code",v);return r};
 const empty=s=>el(s,"p",t("No observations yet. Check local configuration and source availability.","هنوز داده‌ای نیست. تنظیمات و دسترسی منبع را بررسی کنید."));
 if(page===0){if(!Object.hasOwn(units,series))series="cpu.busy_bp";
 const grid=el(view,"div","","grid");
 for(const [k,l] of Object.entries(units)){const card=el(grid,"article");el(card,"small",t(...l));el(card,"b",format(k,values[k]));button(card,t("History","تاریخچه"),()=>{series=k;render()})}
 const s=section(t(...units[series]));chart(s,data.history,series);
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
 const r=line(s,id,track.level===2?t("Critical","بحرانی"):t("Warning","هشدار"));r.classList.add("warning");
 if(data.role==="admin"){if(!track.ack)button(r,t("Acknowledge","تأیید"),()=>request("ack",{id}));if(track.silence<data.now)button(r,t("Mute 1h","سکوت یک ساعت"),()=>request("silence",{id}))}
 }
 if(!data.events.length)el(s,"p",t("No recorded transitions","تغییری ثبت نشده است"));
 for(const e of data.events.slice(page===0?-5:-50).reverse()){line(s,e.metric+" · "+e.state,format(e.metric,e.value)+" · "+date(e.at));el(s,"small",e.recommendation)}
 line(s,t("Webhook queued / lost","صف وب‌هوک / ازدست‌رفته"),data.queued+" / "+data.lost)
 }
 if(page===9)el(section("Telegram"),"p",data.telegram?t("Configuration present. Check delivery with inm-monitor telegram status.","تنظیمات موجود است. وضعیت تحویل را با inm-monitor telegram status ببینید."):t("No telegram.toml configured.","تلگرام تنظیم نشده است."));
 if(page===10){const s=section(labels()[10]);line(s,t("Database","پایگاه داده"),data.storage+" B");line(s,t("Role","نقش"),data.role);line(s,t("Sample history","تاریخچه نمونه‌ها"),data.history.length);line(s,t("Refresh interval","فاصله به‌روزرسانی"),"30 s")}
 if(page===13){const s=section(labels()[13]);if(data.pages)editStatus(s);else empty(s)}
 if(page===12){const s=section(labels()[12]);if(data.campaigns)editAd(s);for(const [id,shows,clicks] of data.stats)line(s,id,shows+" "+t("impressions","نمایش")+" · "+clicks+" "+t("clicks","کلیک"))}
 placement(view,data.sponsors.footer,"footer");
 if(page===11){const s=section(labels()[11]);if(!data.logs.length)empty(s);for(const [at,log] of [...data.logs].reverse())line(s,log,date(at))}
}
async function request(path="api",body){
 try{
 const res=await fetch("/"+path,body?{method:"POST",headers:{"Content-Type":"application/json","X-CSRF":data?.csrf||""},body:JSON.stringify(body)}:{});
 if(res.status===401||path==="logout"&&res.ok){data=null;page=0;series="cpu.busy_bp";$("#view").replaceChildren();$("#shell").hidden=$("#logout").hidden=true;$("#login").hidden=false;if(path!=="login")return}
 if(!res.ok)throw Error();
 $("#error").hidden=true;
 if(path!=="api")return request();
 data=await res.json();$("#login").hidden=true;$("#shell").hidden=$("#logout").hidden=false;render();
 }catch{const e=$("#error");e.hidden=false;e.textContent=t("Request failed. Check credentials, source and service. Displayed data may be stale.","درخواست ناموفق بود. اطلاعات ورود و سرویس را بررسی کنید. داده‌ها ممکن است کهنه باشند.");}
}
$("#login").onsubmit=e=>{e.preventDefault();request("login",{role:$("#role").value,password:$("#password").value});$("#password").value=""};
$("#logout").onclick=()=>request("logout",{});$("#refresh").onclick=()=>request();
$("#lang").onclick=()=>{fa=!fa;localStorage.lang=fa?"fa":"en";locale()};
$("#theme").onclick=()=>{theme=localStorage.theme=({system:"dark",dark:"light",light:"system"})[theme];locale()};
matchMedia("(prefers-color-scheme: dark)").onchange=locale;
window.onresize=()=>{if(!$(".editor"))render()};locale();request();setInterval(()=>{if(data&&!document.hidden&&!$(".editor"))request()},30000);

fetch("/placement").then(r=>r.json()).then(ad=>placement($("#login"),ad,"login"));
