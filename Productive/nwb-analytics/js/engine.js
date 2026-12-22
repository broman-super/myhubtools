/* NWB Analytics V2 — pure data engine, browser + Node. */
(function(root,factory){const e=factory();if(typeof module==='object'&&module.exports)module.exports=e;else root.NWB=e})(typeof globalThis!=='undefined'?globalThis:this,function(){
'use strict';
const sum=(a,f=x=>x)=>a.reduce((s,x)=>s+(Number(f(x))||0),0),group=(a,f)=>{const m=new Map();for(const x of a){let k=f(x);if(!m.has(k))m.set(k,[]);m.get(k).push(x)}return m},txt=v=>String(v??'').trim(),pct=(n,d)=>d?n/d:0,round=n=>Math.round(n), money=(v,sh=false)=>{
 if(typeof v==='number')return Number.isFinite(v)?v:NaN; let s=txt(v).replace(/^(Rp\.?\s*)/i,'').replace(/\s/g,'');if(!s||s==='-')return 0;
 if(sh&&/^-?\d{1,3}(\.\d{3})+(,\d+)?$/.test(s))s=s.replace(/\./g,'').replace(',','.');else if(sh&&/^-?\d+,\d+$/.test(s))s=s.replace(',','.');else if(!sh&&/^-?\d{1,3}(,\d{3})+(\.\d+)?$/.test(s))s=s.replace(/,/g,'');
 return /^-?\d+(\.\d+)?$/.test(s)?Number(s):NaN;
};
const date=v=>{if(v==null||v==='')return null;let y,m,d,h=0,mi=0,s=0;if(typeof v==='number'){const x=new Date(Math.round((v-25569)*86400000));return Number.isFinite(+x)?{day:x.toISOString().slice(0,10),hour:x.getUTCHours(),ts:+x}:null}let a=txt(v).match(/^(\d{4})[-\/](\d{1,2})[-\/](\d{1,2})(?:[ T](\d{1,2}):(\d{2})(?::(\d{2}))?)?$/);if(a)[,y,m,d,h=0,mi=0,s=0]=a;else{a=txt(v).match(/^(\d{1,2})[-\/](\d{1,2})[-\/](\d{4})(?:[ T](\d{1,2}):(\d{2})(?::(\d{2}))?)?$/);if(!a)return null;[,d,m,y,h=0,mi=0,s=0]=a}const x=new Date(Date.UTC(+y,+m-1,+d,+h,+mi,+s));if(x.getUTCFullYear()!==+y||x.getUTCMonth()!==+m-1||x.getUTCDate()!==+d||+h>23||+mi>59||+s>59)return null;return {day:x.toISOString().slice(0,10),hour:+h,ts:+x}};
const dayAdd=(d,n)=>new Date(Date.parse(d+'T00:00:00Z')+n*86400000).toISOString().slice(0,10);
const provinces=['Aceh','Sumatera Utara','Sumatera Barat','Riau','Kepulauan Riau','Jambi','Sumatera Selatan','Bengkulu','Lampung','Kepulauan Bangka Belitung','Banten','DKI Jakarta','Jawa Barat','Jawa Tengah','DI Yogyakarta','Jawa Timur','Bali','Nusa Tenggara Barat','Nusa Tenggara Timur','Kalimantan Barat','Kalimantan Tengah','Kalimantan Selatan','Kalimantan Timur','Kalimantan Utara','Sulawesi Utara','Gorontalo','Sulawesi Tengah','Sulawesi Barat','Sulawesi Selatan','Sulawesi Tenggara','Maluku','Maluku Utara','Papua Barat','Papua Barat Daya','Papua','Papua Tengah','Papua Pegunungan','Papua Selatan'];
const alias={'nanggroe aceh darussalam':'Aceh','d.i. aceh':'Aceh','di aceh':'Aceh','west java':'Jawa Barat','central java':'Jawa Tengah','east java':'Jawa Timur','jakarta':'DKI Jakarta','jakarta raya':'DKI Jakarta','dki jakarta':'DKI Jakarta','special capital region of jakarta':'DKI Jakarta','yogyakarta':'DI Yogyakarta','daerah istimewa yogyakarta':'DI Yogyakarta','d.i. yogyakarta':'DI Yogyakarta','bangka belitung':'Kepulauan Bangka Belitung','riau islands':'Kepulauan Riau','west sumatra':'Sumatera Barat','north sumatra':'Sumatera Utara','south sumatra':'Sumatera Selatan','west kalimantan':'Kalimantan Barat','central kalimantan':'Kalimantan Tengah','south kalimantan':'Kalimantan Selatan','east kalimantan':'Kalimantan Timur','north kalimantan':'Kalimantan Utara','south sulawesi':'Sulawesi Selatan','north sulawesi':'Sulawesi Utara','central sulawesi':'Sulawesi Tengah','west sulawesi':'Sulawesi Barat','southeast sulawesi':'Sulawesi Tenggara','west nusa tenggara':'Nusa Tenggara Barat','east nusa tenggara':'Nusa Tenggara Timur','north maluku':'Maluku Utara','west papua':'Papua Barat','southwest papua':'Papua Barat Daya','central papua':'Papua Tengah','highland papua':'Papua Pegunungan','south papua':'Papua Selatan'};
function province(v){let s=txt(v).replace(/\s*\([^)]*\)/g,'').replace(/\s+province$/i,'').trim();let k=s.toLowerCase();return alias[k]||provinces.find(p=>p.toLowerCase()===k)||s||'Tidak diketahui'}
function pseudonym(v,p){if(!txt(v))return '';let h=2166136261;for(const c of p+'|'+txt(v).toLowerCase()){h^=c.charCodeAt(0);h=Math.imul(h,16777619)}return 'B-'+(h>>>0).toString(36)}
function normalize(matrix,source=''){
 const hi=matrix.findIndex(r=>r.some(x=>['order id','no. pesanan'].includes(txt(x).toLowerCase()))); if(hi<0)throw Error('Header Order ID / No. Pesanan tidak ditemukan.');
 const headers=matrix[hi].map(txt),sh=headers.some(x=>x.toLowerCase()==='no. pesanan'),platform=sh?'Shopee':'TikTok',lookup=new Map(headers.map((h,i)=>[h.toLowerCase(),i]));
 const keys=sh?{id:'No. Pesanan',status:'Status Pesanan',date:'Waktu Pesanan Dibuat',amount:'Total Pembayaran',qty:'Jumlah',sku:'Nomor Referensi SKU',name:'Nama Produk'}:{id:'Order ID',status:'Order Status',date:'Created Time',amount:'Order Amount',qty:'Quantity',sku:'Seller SKU',name:'Product Name'};
 const missing=Object.values(keys).filter(x=>!lookup.has(x.toLowerCase()));if(missing.length)throw Error('Kolom wajib hilang: '+missing.join(', '));
 let diagnostics={source,platform,rows:0,description:0,rejected:0,warnings:0,missingSku:0,conflicts:0,refundAmbiguous:0,duplicateRows:0,duplicateItems:0,examples:[],rawOrderAmount:0,rawQty:0};let orders=new Map(),itemSeen=new Map(),seenRows=new Set();
 const issue=(row,msg,hard=false)=>{diagnostics[hard?'rejected':'warnings']++;if(diagnostics.examples.length<20)diagnostics.examples.push('Baris '+row+': '+msg)};
 for(let ri=hi+1;ri<matrix.length;ri++){
  let r=matrix[ri], get=k=>r[lookup.get(k.toLowerCase())], id=txt(get(keys.id));if(r.every(x=>txt(x)===''))continue;if(/unique order id/i.test(id)){diagnostics.description++;continue}diagnostics.rows++;let signature=JSON.stringify(r);if(seenRows.has(signature)){diagnostics.duplicateRows++;issue(ri+1,'Baris identik persis dilewati');continue}seenRows.add(signature);
  let created=date(get(keys.date)), qty=money(get(keys.qty),sh), amount=money(get(keys.amount),sh);if(!id||(typeof get(keys.id)==='number'&&!Number.isSafeInteger(get(keys.id)))||!created||!txt(get(keys.status))||!txt(get(keys.qty))||!txt(get(keys.amount))||!Number.isSafeInteger(qty)||qty<=0||!Number.isFinite(amount)||amount<0){issue(ri+1,'ID, status, tanggal, kuantitas atau nominal tidak valid',true);continue}
  const n=k=>{let v=money(get(k),sh);if(!Number.isFinite(v)||v<0){issue(ri+1,'Nominal/kuantitas '+k+' tidak valid; digunakan 0');return 0}return v},g=k=>txt(get(k)),dt=k=>date(get(k));
  let rawStatus=g(keys.status), low=rawStatus.toLowerCase(), cancelled=/batal|cancel/.test(low),completed=!cancelled&&/selesai|completed/.test(low),status=cancelled?'Batal':completed?'Selesai':/dikirim|ship/.test(low)?'Dikirim':rawStatus;
  let sku=g(keys.sku), skuId=sh?'':g('SKU ID');if(!sku){diagnostics.missingSku++;issue(ri+1,'Seller SKU kosong');sku=sh?g('SKU Induk')||'Tanpa SKU '+g(keys.name)+' '+g('Nama Variasi'):skuId||'Tanpa SKU '+g(keys.name)}
  const pmethod=g(sh?'Metode Pembayaran':'Payment Method')||'Tidak diketahui', pay=/cod|bayar di tempat/i.test(pmethod)?'COD':pmethod==='Tidak diketahui'?'Tidak diketahui':'Non-COD';
  const ret=Math.min(qty,n(sh?'Returned quantity':'Sku Quantity of return'));
  let before=sh?n('Harga Awal')*qty:n('SKU Subtotal Before Discount'),after=n(sh?'Subtotal Pesanan':'SKU Subtotal After Discount'),sd=n(sh?'Diskon Dari Penjual':'SKU Seller Discount')+(sh?n('Paket Diskon (Diskon dari Penjual)'):0),pd=n(sh?'Diskon Dari Shopee':'SKU Platform Discount')+(sh?n('Paket Diskon (Diskon dari Shopee)'):0);
  let refund=sh?(qty?after*ret/qty:0):n('Order Refund Amount');
  const item={sku,skuId,name:g(keys.name)||'Produk',variation:g(sh?'Nama Variasi':'Variation')||'Default',qty,returned:ret,before,after,sellerDiscount:sd,platformDiscount:pd,refund};
  let key=platform+'::'+id,o=orders.get(key);
  if(!o){let reason=g(sh?'Alasan Pembatalan':'Cancel Reason'),cancelBy=sh?(/pembeli/i.test(reason)?'Pembeli':/sistem/i.test(reason)?'Sistem':/penjual/i.test(reason)?'Penjual':'Tidak diketahui'):g('Cancel By')||'Tidak diketahui';
   o={key,platform,id,status,rawStatus,substatus:sh?'':g('Order Substatus'),cancelled,completed,returned:false,created,paid:dt(sh?'Waktu Pembayaran Dilakukan':'Paid Time'),rts:dt(sh?'Waktu Pengiriman Diatur':'RTS Time'),shipped:sh?null:dt('Shipped Time'),delivered:dt(sh?'Waktu Pesanan Selesai':'Delivered Time'),deadline:sh?dt('Pesanan Harus Dikirimkan Sebelum (Menghindari keterlambatan)'):null,cancelledAt:sh?null:dt('Cancelled Time'),amount,refund:0,refundKind:sh?'Estimasi dari unit retur':'Dilaporkan',sellerVoucher:sh?n('Voucher Ditanggung Penjual'):0,platformVoucher:sh?n('Voucher Ditanggung Shopee')+n('Potongan Koin Shopee')+n('Diskon Kartu Kredit'):n('Payment platform discount'),shipping:n(sh?'Ongkos Kirim Dibayar oleh Pembeli':'Shipping Fee After Discount'),shippingOriginal:n(sh?'Perkiraan Ongkos Kirim':'Original Shipping Fee'),shippingSub:n(sh?'Estimasi Potongan Biaya Pengiriman':'Shipping Fee Platform Discount'),buyerFee:sh?0:n('Buyer Service Fee')+n('Handling Fee'),returnShipping:sh?n('Ongkos Kirim Pengembalian Barang'):0,province:province(g(sh?'Provinsi':'Province')),city:g(sh?'Kota/Kabupaten':'Regency and City')||'Tidak diketahui',payment:pmethod,pay,courier:g(sh?'Opsi Pengiriman':'Delivery Option')||'Tidak diketahui',buyer:pseudonym(g(sh?'Username (Pembeli)':'Buyer Username'),platform),creator:sh?'':g('Creator Handle'),channel:sh?'Shopee Marketplace':(g('Purchase Channel')||'TikTok')+' · '+(g('Order Channel')||'Tidak diketahui'),reason,cancelBy,items:[]};orders.set(key,o);diagnostics.rawOrderAmount+=amount;
  }else if(o.amount!==amount||o.status!==status||o.created.day!==created.day){diagnostics.conflicts++;issue(ri+1,'Konflik data level order; nilai pertama dipakai')}
  const itemKey=item.sku+'|'+item.variation,seenItems=itemSeen.get(key)||(itemSeen.set(key,new Set()),itemSeen.get(key));
  if(seenItems.has(itemKey)){diagnostics.duplicateItems++;issue(ri+1,'Item duplikat dalam pesanan yang sama (SKU dan variasi) dilewati');continue}seenItems.add(itemKey);
  o.items.push(item);diagnostics.rawQty+=qty;o.returned ||= !cancelled&&(ret>0||refund>0||/return|refund|disetujui/i.test(g(sh?'Status Pembatalan/ Pengembalian':'Cancelation/Return Type')));
 }
 for(const o of orders.values()){
  let vals=o.items.map(i=>i.refund).filter(x=>x>0);
  // Different row refunds in supplied TikTok export are SKU allocations; repeated amounts can be ambiguous.
  if(o.platform==='TikTok'&&vals.length>1&&new Set(vals).size===1){o.refund=vals[0];o.refundKind='Ambigu: nilai berulang, dihitung sekali';diagnostics.refundAmbiguous++}else o.refund=sum(vals);
 }
 diagnostics.unique=orders.size;return {orders:[...orders.values()],diagnostics};
}
function merge(existing,incoming,mode='merge'){const m=new Map((mode==='replace'?[]:existing).map(o=>[o.key,o])),stats={added:0,updated:0,skipped:0,conflict:0};for(const o of incoming){const old=m.get(o.key);if(!old){m.set(o.key,o);stats.added++}else if(JSON.stringify(old)===JSON.stringify(o)){stats.skipped++}else if((old.completed||old.cancelled)&&!o.completed&&!o.cancelled||o.items.length<old.items.length||old.created.day!==o.created.day||Math.max(old.paid?.ts||0,old.rts?.ts||0,old.shipped?.ts||0,old.delivered?.ts||0,old.cancelledAt?.ts||0)>Math.max(o.paid?.ts||0,o.rts?.ts||0,o.shipped?.ts||0,o.delivered?.ts||0,o.cancelledAt?.ts||0)){stats.conflict++}else{m.set(o.key,o);stats.updated++}}return {orders:[...m.values()],stats}}
const productKey=(o,i,config={})=>config.mapping?.[o.platform+'::'+i.sku]||o.platform+'::'+i.sku;
function hpp(o,i,c={}){const v=c.hpp?.[productKey(o,i,c)];if(typeof v==='number')return v;const history=Array.isArray(v)?v.filter(x=>x.date<=o.created.day).sort((a,b)=>b.date.localeCompare(a.date)):[];return history.length?history[0].cost:null}
function financial(o,c={}){let gross=sum(o.items,i=>i.before),sellerDiscount=sum(o.items,i=>i.sellerDiscount)+o.sellerVoucher,net=Math.max(0,gross-sellerDiscount-o.refund),units=sum(o.items,i=>Math.max(0,i.qty-i.returned)),covered=sum(o.items,i=>hpp(o,i,c)!=null?i.qty:0),cost=sum(o.items,i=>(hpp(o,i,c)||0)*i.qty),feeRate=c.fees?.[o.platform]??null,fee=net*(feeRate||0)/100,pack=Number(c.pack||0),extra=Number(c.extra||0),profit=net-cost-fee-pack-extra;return {gross,sellerDiscount,net,units,covered,cost,fee,pack,extra,profit,known:covered===sum(o.items,i=>i.qty)&&feeRate!=null&&c.pack!=null&&c.extra!=null}}
function metrics(orders,c={}){let active=orders.filter(o=>!o.cancelled),complete=orders.filter(o=>o.completed),fin=active.map(o=>financial(o,c)),qty=sum(active,o=>sum(o.items,i=>i.qty));return {orders:orders.length,active:active.length,completed:complete.length,cancelled:orders.filter(o=>o.cancelled).length,paid:orders.filter(o=>o.paid).length,returned:active.filter(o=>o.returned).length,buyerGross:sum(orders,o=>o.amount),buyerActive:sum(active,o=>o.amount),buyerNet:sum(active,o=>Math.max(0,o.amount-o.refund)),refund:sum(active,o=>o.refund),cancelRefund:sum(orders.filter(o=>o.cancelled),o=>o.refund),cancelValue:sum(orders.filter(o=>o.cancelled),o=>o.amount),qty,units:sum(fin,f=>f.units),gross:sum(fin,f=>f.gross),discount:sum(fin,f=>f.sellerDiscount),sellerNet:sum(fin,f=>f.net),cost:sum(fin,f=>f.cost),fee:sum(fin,f=>f.fee),pack:sum(fin,f=>f.pack),extra:sum(fin,f=>f.extra),profit:sum(fin,f=>f.profit),coverage:pct(sum(fin,f=>f.covered),qty),profitKnown:active.length>0&&fin.every(f=>f.known)}}
/* Alur pesanan: kategori pengurangan saling eksklusif, satu pesanan dihitung sekali.
   Shopee tidak memiliki waktu serah paket di ekspor ini, sehingga alasan pengiriman
   gagal menjadi bukti pendukung. Waktu pengiriman diatur (RTS) saja bukan bukti dikirim. */
function funnel(orders){
 const shippingCancel=o=>{if(!o.cancelled)return false;const reason=txt(o.reason);
   const failed=/pengiriman(?:\s+paket)?\s+gagal|gagal\s+(?:dikirim|diantar|pengiriman)|delivery\s+failed|failed\s+delivery|return(?:ed)?\s+to\s+sender|paket\s+dikembalikan\s+ke\s+penjual/i.test(reason);
   const shipped=Number.isFinite(o.shipped?.ts)&&(!Number.isFinite(o.cancelledAt?.ts)||o.shipped.ts<=o.cancelledAt.ts);
   return failed||shipped;
 };
 const hasItemReturn=o=>(o.items||[]).some(i=>Number(i.returned)>0);
 const hasRefund=o=>Number(o.refund)>0;
 const hasReturn=o=>!!o.returned||hasItemReturn(o)||hasRefund(o);
 const groups={all:orders.slice(),cancelled:[],cancelOther:[],cancelShipping:[],active:[],returned:[],returnGoods:[],refund:[],both:[],returnOnly:[],refundOnly:[],returnUnspecified:[],pending:[],success:[],afterOther:[],noReturn:[],cancelRefund:[]};
 for(const o of orders){
   if(o.cancelled){groups.cancelled.push(o);if(hasRefund(o))groups.cancelRefund.push(o);
    if(shippingCancel(o)){groups.cancelShipping.push(o);groups.afterOther.push(o)}else groups.cancelOther.push(o);
    continue;
   }
   groups.afterOther.push(o);groups.active.push(o);
   if(hasReturn(o)){groups.returned.push(o);let g=hasItemReturn(o),r=hasRefund(o);if(g)groups.returnGoods.push(o);if(r)groups.refund.push(o);groups[g&&r?'both':g?'returnOnly':r?'refundOnly':'returnUnspecified'].push(o);continue}
   groups.noReturn.push(o);
   if(o.completed)groups.success.push(o);else groups.pending.push(o);
 }
 const counts=Object.fromEntries(Object.entries(groups).map(([k,v])=>[k,v.length]));
 return {groups,counts};
}
function products(orders,c={}){let m=new Map();for(const o of orders.filter(o=>!o.cancelled)){let f=financial(o,c),base=sum(o.items,i=>Math.max(0,i.before-i.sellerDiscount));for(const i of o.items){let key=productKey(o,i,c),p=m.get(key)||{key,name:i.name,sku:i.sku,platform:o.platform,qty:0,ret:0,net:0,cost:0,covered:0,profit:0,feeKnown:true,orders:new Set()};let share=base?Math.max(0,i.before-i.sellerDiscount)/base:1/o.items.length,rev=f.net*share,h=hpp(o,i,c);p.feeKnown&&=c.fees?.[o.platform]!=null;p.qty+=i.qty;p.ret+=i.returned;p.net+=rev;p.cost+=(h||0)*i.qty;p.covered+=h==null?0:i.qty;p.profit+=rev-(h||0)*i.qty-(f.fee+f.pack+f.extra)*share;p.orders.add(o.key);m.set(key,p)}}return [...m.values()].map(p=>({...p,orders:p.orders.size,known:p.qty===p.covered&&p.feeKnown&&c.pack!=null&&c.extra!=null})).sort((a,b)=>b.net-a.net)}
return {sum,group,txt,pct,money,date,dayAdd,provinces,province,pseudonym,normalize,merge,metrics,funnel,financial,products,productKey,hpp};
});
