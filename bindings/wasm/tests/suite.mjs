export async function run(m,load){
 const {Epoch,Duration,TimeContext,UtcDateTime,ScientificContext,NaifEt,SclkKernel,Bdt,TimeSeries,models,calendar}=m;
 let count=0;const eq=(a,b,msg='')=>{count++;if(a!==b)throw Error(`${msg}: ${a} !== ${b}`)};
 const throws=(f,code)=>{count++;try{f()}catch(e){if(e instanceof WebAssembly.RuntimeError||typeof e.code!=='string')throw e;if(code&&e.code!==code)throw e;return}throw Error(`Expected error ${code}`)};
 const bits=x=>{const a=new DataView(new ArrayBuffer(8));a.setFloat64(0,x);return a.getBigUint64(0).toString(16).padStart(16,'0')};
 eq(m.version(),'0.2.10');
 for(const v of [-(1n<<63n),(1n<<63n)-1n,9007199254740993n]){const e=new Epoch(v);eq(e.seconds,v);eq(Epoch.fromJSON(JSON.parse(JSON.stringify(e))).seconds,v);e.free();throws(()=>e.seconds,'Disposed');}
 throws(()=>new Epoch(1n<<63n),'Overflow');throws(()=>new Epoch(-(1n<<63n)-1n),'Overflow');throws(()=>new Epoch(1),'Type');throws(()=>new Epoch(0n,1n<<64n),'Overflow');
 const e=new Epoch(0n,-1n);eq(e.seconds,-1n);eq(e.nanoseconds,999999999);eq(e.add(new Duration(1n)).seconds,0n);
 for(const v of [NaN,Infinity,-Infinity]){throws(()=>Epoch.fromTaiSeconds(v),'NonFinite');throws(()=>Duration.fromSeconds(v),'NonFinite');throws(()=>new NaifEt(v),'NonFinite');}
 throws(()=>new UtcDateTime(2000.5,1,1),'Range');throws(()=>new UtcDateTime(2000,NaN,1),'NonFinite');throws(()=>new UtcDateTime(2000,257,1),'Range');
 const d=new Duration(-1n);eq(d.totalNanoseconds,-1n);eq(d.floor(new Duration(10n)).totalNanoseconds,-10n);eq(d.ceil(new Duration(10n)).totalNanoseconds,0n);throws(()=>d.floor(new Duration(0n)),'Range');
 const c=new TimeContext();const leap=new UtcDateTime(2016,12,31,23,59,60.5);eq(c.epochToUtc(c.utcToEpoch(leap)).second,60.5);throws(()=>c.utcToEpoch(new UtcDateTime(2017,12,31,23,59,60)),'InvalidLeapSecond');
 throws(()=>leap.toDate(),'InvalidLeapSecond');throws(()=>c.toEpoch(new ScientificContext().toTdb(new Epoch(0n))),'Type');
 eq(calendar.toJdn(2000,1,1),2451545n);eq(calendar.fromJdn(2451545n)[0],2000);eq(m.parseKernelDate('@2001-FEB-29').day,1);
 let utcCount=0,maxUtcError=0;
 for(const line of (await load('tests/golden/utc_to_et.csv')).trim().split(/\r?\n/).slice(1)){const [s,v]=line.split(',');const a=s.match(/^(\d+)-(\d+)-(\d+)T(\d+):(\d+):([\d.]+)$/);if(!a)continue;const u=new UtcDateTime(...a.slice(1).map(Number));const actual=c.utcToEt(u).seconds;const delta=Math.abs(actual-Number(v));maxUtcError=Math.max(maxUtcError,delta);if(delta>1e-6)throw Error(`UTC oracle mismatch ${line} ${actual}`);utcCount++;}
 let checkedUtcCount=0;for(const line of (await load('tests/golden/contract_utc.csv')).split(/\r?\n/).filter(l=>l&&!l.startsWith('#')&&!l.startsWith('year,'))){const f=line.split(',');eq(bits(c.utcToEt(new UtcDateTime(...f.slice(0,6).map(Number))).seconds),f[7],line);checkedUtcCount++;}
 let sclkCount=0;const kernels=new Map([[-74,new SclkKernel(await load('tests/kernels/MRO_SCLKSCET.00120.tsc'),-74)],[-28,new SclkKernel(await load('tests/kernels/juice_step_250412_v01.tsc'),-28)]]);
 const fromBits=s=>{const a=new DataView(new ArrayBuffer(8));a.setBigUint64(0,BigInt('0x'+s));return a.getFloat64(0)};
 for(const line of (await load('tests/golden/sclk.csv')).split(/\r?\n/).filter(l=>l&&!l.startsWith('#')).slice(1)){const[id,dir,input,expected]=line.split(',');const k=kernels.get(Number(id));const v=fromBits(input);const a=dir==='forward'?k.ticksToEt(v,c).seconds:k.etToTicks(new NaifEt(v),c);eq(bits(a),expected,line);sclkCount++;}
 let dtdbCount=0,maxDtdbError=0;
 for(const line of (await load('tests/golden/dtdb.csv')).split(/\r?\n/).filter(l=>l&&!l.startsWith('#')).slice(1)){const[j,v]=line.split(',').map(Number);const delta=Math.abs(models.dtdbMinusTt(j)-v);maxDtdbError=Math.max(maxDtdbError,delta);if(delta>1e-15)throw Error(`ERFA mismatch ${line}: ${delta}`);dtdbCount++;}
 let observerCount=0;
 for(const line of (await load('tests/golden/dtdb_observer.csv')).split(/\r?\n/).filter(l=>l&&!l.startsWith('#')).slice(1)){const a=line.split(',').map(Number);const expected=a.pop();const actual=models.dtdbAtObserver(...a);if(Math.abs(actual-expected)>1e-15)throw Error(`Observer mismatch ${line}: ${actual}`);observerCount++;}
 const batch=c.utcToEtBatch([leap,new UtcDateTime(2000,1,1)]);eq(batch[0],c.utcToEt(leap).seconds);eq(c.etToUtcBatch(batch)[0].second,60.5);
 const b=new Bdt(0n);eq(b.toEpoch().seconds,189388833n);eq(Bdt.fromUtc(new UtcDateTime(2006,1,1),c).seconds,0n);eq(Bdt.fromWeekNanoseconds(-1n,604799999999999n).seconds,-1n);eq(Bdt.fromJSON(JSON.parse(JSON.stringify(b))).seconds,0n);
 const series=[...new TimeSeries(new Epoch(0n),new Epoch(0n,2n),new Duration(1n))];eq(series.length,3);eq(series[2].nanoseconds,2);
 const ep=m.EopTable.fromSamples([{mjd:57753,ut1MinusUtc:-0.4089,observed:true},{mjd:57754,ut1MinusUtc:0.5911,observed:true},{mjd:57755,ut1MinusUtc:0.5907,observed:false}]);const sample=c.utcToEpoch(new UtcDateTime(2017,1,1,12));const ut1=ep.toUt1(sample,c);eq(ep.fromUt1(ut1,c).seconds,sample.seconds);eq(ep.fromUt1Batch([ut1],c)[0].seconds,sample.seconds);eq(ep.observedOnly().metadata.samples.length,2);throws(()=>ep.interpolate(NaN),'NonFinite');throws(()=>ep.fromUt1(1e300,c));
 const custom=TimeContext.fromEntries(c.metadata.entries.map(([j,o])=>[BigInt(j),o]),c.metadata.deltet);eq(custom.utcToEt(leap).seconds,c.utcToEt(leap).seconds);eq(custom.select({source:'Sofa'}).metadata.source,'Sofa');eq(custom.metadata.source,'IersOnly');const native=new m.NaifUtcContext(c.metadata.entries.map(([j,o])=>[BigInt(j),o]),c.metadata.deltet);eq(native.etToSpiceJulianUtc(new NaifEt(0)).days,c.etToSpiceJulianUtc(new NaifEt(0)).days);
 for(const ns of [-(1n<<63n)*1000000000n,((1n<<63n)-1n)*1000000000n+999999999n])eq(new Duration(ns).totalNanoseconds,ns);throws(()=>new Duration(1n<<127n),'Overflow');throws(()=>new Duration(-(1n<<127n)-1n),'Overflow');throws(()=>new Epoch((1n<<63n)-1n).difference(new Epoch(-(1n<<63n))),'Overflow');eq(Duration.fromParts(-1n,999999999n).totalNanoseconds,-1n);eq(new Duration(-11n).divide(2n).totalNanoseconds,-5n);throws(()=>new Duration(1n).divide(0n),'Range');
 throws(()=>c.utcToEtBatch([new UtcDateTime(2000,1,1),new UtcDateTime(2017,12,31,23,59,60)]),'InvalidLeapSecond');throws(()=>new ScientificContext().toTdb(new Epoch(9007199254740993n)),'OutsideModelRange');
 eq(c.format(leap,{precision:3}),'2016-12-31T23:59:60.500Z');throws(()=>c.format(leap,{precision:NaN}),'NonFinite');
 const raw=await import('../pkg/stkcraft_time.js');throws(()=>new raw.RawEpoch(1n<<64n,0n),'Overflow');throws(()=>new raw.RawEpoch(0n,NaN),'Type');throws(()=>new raw.RawDuration(1n<<128n),'Overflow');const rc=new raw.RawContext();throws(()=>rc.utc_to_epoch([2000,257,1,0,0,0],'Gregorian'),'Range');throws(()=>rc.utc_to_epoch([2000,NaN,1,0,0,0],'Gregorian'),'NonFinite');throws(()=>c.epochToUtc(new Epoch((1n<<63n)-1n)),'EpochOutOfRange');throws(()=>c.etToUtcBatch([1e18]),'EpochOutOfRange');throws(()=>models.dtdbMinusTt(1e300),'NonFinite');
 const modern=new UtcDateTime(2024,1,1,0,0,0.123456789);const legacy=m.compatibility.utcToEt(modern,c);eq(legacy,m.compatibility.taiToEt(c.utcToEpoch(modern),c));eq(m.compatibility.etToTai(legacy,c).seconds,m.compatibility.etToTai(m.compatibility.toScale(c.utcToEpoch(modern),'ET',c),c).seconds);
 eq(ep.toUt1Batch([sample],c)[0],ut1);eq(c.utcToUt1(new UtcDateTime(2017,1,1,12),ep),ut1);
 throws(()=>models.sofaDeltaAt(41317),'UtcOutOfRange');
 const altered=TimeContext.fromEntries([[2451545n,32]],[33,.001657,.01671,6.239996,1.99096871e-7]);
 const ttZero=new Epoch(43167n,816000000n);
 for(const scale of ['TT','TCG','TCB.IAU','TDB.IAU','TDB.Compact']){
   const value=c.toScale(ttZero,scale);
   eq(altered.toScale(ttZero,scale),value,scale);
   eq(altered.fromScale(value,scale).difference(c.fromScale(value,scale)).totalNanoseconds,0n,scale);
 }
 eq(altered.toScale(ttZero,'TT'),0);
 eq(c.toScale(new Epoch(-630719981n,1n),'GPS'),1e-9);
 eq(c.fromScale(1e-9,'GPS').nanoseconds,1);
 throws(()=>m.EopTable.fromSamples([{mjd:51544.5,ut1MinusUtc:0,observed:true}]),'EopParse');
 const pathological=TimeContext.fromEntries([[2451545n,32]],[Number.MAX_VALUE,.001657,.01671,6.239996,1.99096871e-7]);throws(()=>pathological.fromScale(0,'TT'),'EpochOutOfRange');const pathologicalRate=TimeContext.fromEntries([[2451545n,32]],[32.184,.001657,.01671,6.239996,Number.MAX_VALUE]);throws(()=>m.compatibility.taiToEt(new Epoch(1n),pathologicalRate),'NonFinite');throws(()=>ep.fromUt1(Number.MAX_VALUE,c),'Ut1OutOfRange');
 const extremeClock=new SclkKernel('KPL/SCLK\n\\begindata\nSCLK01_N_FIELDS_1=(1)\nSCLK01_MODULI_1=(1000)\nSCLK01_COEFFICIENTS_1=(0 1e300 1)\n\\begintext',-1);throws(()=>extremeClock.ticksToEpoch(0,c),'EpochOutOfRange');throws(()=>extremeClock.parallelSeconds(Number.MAX_VALUE),'NonFinite');throws(()=>c.format(new UtcDateTime(2147483647,12,31,23,59,59.9999),{precision:0}),'EpochOutOfRange');
 for(let ms=0;ms<60000;ms++){const date=new Date(Date.UTC(2024,0,1,0,0,0,ms));eq(UtcDateTime.fromDate(date).toDate().getTime(),date.getTime());}
 for(const scale of ['ET','TT','GPS','TCG','TCB.IAU','TDB.Compact','TDB.IAU'])throws(()=>pathological.fromScale(Number.MAX_VALUE,scale));for(const scale of ['TT','TCG','TCB.IAU','TDB.Compact'])throws(()=>pathological.fromScale(0,scale),'EpochOutOfRange');throws(()=>m.compatibility.etToTai(2,pathologicalRate),'NonFinite');throws(()=>m.compatibility.etToUtc(2,pathologicalRate),'NonFinite');throws(()=>extremeClock.ticksToEtBatch([Number.MAX_VALUE],c),'NonFinite');throws(()=>ep.fromUt1Batch([Number.MAX_VALUE],c),'Ut1OutOfRange');throws(()=>TimeContext.fromEntries([[(1n<<63n)-1n,32]],[32.184,.001657,.01671,6.239996,1.99096871e-7]),'Range');throws(()=>m.EopTable.fromSamples([{mjd:Number.MAX_VALUE,ut1MinusUtc:0,observed:true}]),'EopParse');throws(()=>new UtcDateTime(2024,1,1,0,0,1.0010001).toDate(),'PrecisionLoss');eq(c.profile,'NaifSpice');eq(new ScientificContext().profile,'IauScientific');eq(c.select({source:'Sofa'}).deltaAtForJdn(calendar.toJdn(1965,1,1)),null);
 const overflowingEop=m.EopTable.fromSamples([{mjd:51544,ut1MinusUtc:Number.MAX_VALUE,observed:true},{mjd:51545,ut1MinusUtc:-Number.MAX_VALUE,observed:true}]);const midday=c.utcToEpoch(new UtcDateTime(2000,1,1,12));throws(()=>overflowingEop.interpolate(51544.5),'NonFinite');throws(()=>overflowingEop.ut1MinusUtc(midday,c),'NonFinite');throws(()=>overflowingEop.toUt1(midday,c),'NonFinite');throws(()=>overflowingEop.toUt1Batch([midday],c),'NonFinite');throws(()=>overflowingEop.fromUt1(0,c),'Ut1OutOfRange');throws(()=>overflowingEop.fromUt1Batch([0],c),'Ut1OutOfRange');throws(()=>m.compatibility.utcToEt(new UtcDateTime(2000,1,1),pathologicalRate),'NonFinite');
 try{overflowingEop.toUt1Batch([midday],c);}catch(e){eq(e.index,0);eq(e instanceof m.TimeError,true);}try{overflowingEop.fromUt1Batch([0],c);}catch(e){eq(e.index,0);eq(e instanceof m.TimeError,true);}
 const amplitudeContext=TimeContext.fromEntries(c.metadata.entries.map(([j,o])=>[BigInt(j),o]),[32.184,1e19,.01671,1.57,1.99096871e-7]);throws(()=>m.compatibility.etToTai(0,amplitudeContext),'EpochOutOfRange');const rawAmplitude=raw.RawContext.from_entries(c.metadata.entries.map(([j,o])=>[BigInt(j),o]),[32.184,1e19,.01671,1.57,1.99096871e-7]);throws(()=>rawAmplitude.legacy_from_et(0),'EpochOutOfRange');
 const offsetText='KPL/SCLK\n\\begindata\nSCLK01_N_FIELDS_1=(1)\nSCLK01_MODULI_1=(1000)\nSCLK01_OFFSETS_1=(9223372036854775807)\nSCLK01_COEFFICIENTS_1=(0 0 1)\n\\begintext';const offsetClock=new SclkKernel(offsetText,-1);eq(offsetClock.fieldsFromTicks(0)[0],(1n<<63n)-1n);throws(()=>offsetClock.fieldsFromTicks(1),'Overflow');const rawOffsetClock=new raw.RawSclk(offsetText,-1);throws(()=>rawOffsetClock.fields(1),'Overflow');
 // Every named numerical scale supports its advertised paired conversion.
 for(const scale of ['TT','GPS','TCG','TCB.IAU','TDB.Compact','TDB.IAU']){const epoch=new Epoch(123456789n,123456789n);const back=c.fromScale(c.toScale(epoch,scale),scale);eq(Math.abs(back.difference(epoch).toSeconds())<1e-6,true,scale);}
 const jumpEntries=[[2451545n,-2147483648],[2451546n,2147483647]];const jumpContext=TimeContext.fromEntries(jumpEntries,c.metadata.deltet);const jumpEpoch=new Epoch(-2147397248n);const jumpEt=jumpContext.toEt(jumpEpoch);
 throws(()=>jumpContext.epochToUtc(jumpEpoch),'Overflow');throws(()=>jumpContext.etToUtc(jumpEt),'Overflow');throws(()=>m.compatibility.etToUtc(jumpEt.seconds,jumpContext),'Overflow');throws(()=>jumpContext.etToUtcBatch([jumpEt.seconds]),'Overflow');
 try{jumpContext.etToUtcBatch([jumpEt.seconds]);}catch(e){eq(e.index,0);}
 const frozenJump=jumpContext.select({frozenAfterJdn:2451545n});eq(frozenJump.epochToUtc(jumpEpoch).year,2000);
 const historicalJump=TimeContext.fromEntries([[2469808n,-2147483648],[2469809n,2147483647]],c.metadata.deltet).select({source:'Sofa'});eq(historicalJump.epochToUtc(c.select({source:'Sofa'}).utcToEpoch(new UtcDateTime(1965,1,1,12))).year,1965);
 const rawJump=new m.NaifUtcContext(jumpEntries,c.metadata.deltet);throws(()=>rawJump.etToSpiceJulianUtc(new NaifEt(0)),'InvalidNaifLeapSeconds');
 let coordinateCount=0,maxCoordinateError=0;
 for(const line of (await load('tests/golden/tcg_tcb.csv')).split(/\r?\n/).filter(l=>l&&!l.startsWith('#')&&!l.startsWith('tai,'))){const f=line.split(',');const a=f[0].match(/^(\d+)-(\d+)-(\d+)T(\d+):(\d+):([\d.]+)$/).slice(1).map(Number);const seconds=(calendar.toJdn(...a.slice(0,3))-2451545n)*86400n+BigInt(a[3]*3600+a[4]*60+Math.floor(a[5]));const epoch=new Epoch(seconds,BigInt(Math.round((a[5]%1)*1e9)));for(const [scale,index] of [['TT',1],['TDB.IAU',2],['TCG',3],['TCB.IAU',4]]){const actual=c.toScale(epoch,scale);const error=Math.abs(actual-Number(f[index]));maxCoordinateError=Math.max(maxCoordinateError,error);eq(error<(scale==='TCG'?5e-7:1e-6),true,`${scale} reference ${line}`);eq(Math.abs(c.fromScale(actual,scale).difference(epoch).toSeconds())<1e-6,true,`${scale} inverse ${line}`);}coordinateCount++;}
 eq(coordinateCount,950);

 // Native partitioned clock and WebGeocalc display paths use captured oracles.
 const mro=kernels.get(-74);
 for(const line of (await load('tests/reference/sclk-partition/et.tsv')).trim().split(/\r?\n/).slice(1)){
   const [clock,etBits,decoded]=line.split('\t');const et=fromBits(etBits);
   eq(bits(mro.nativeSclkToEt(clock,c).seconds),etBits,line);
   eq(mro.nativeEtToSclk(new NaifEt(et),c),decoded,line);
 }
 throws(()=>mro.nativeSclkToEt('PI/0',c),'SPICE(NOTINPART)');
 const source=await load('tests/kernels/synthetic_partition_reset.tsc');
 const checked=SclkKernel.parseNative(source,-999);
 eq(checked.decodeNativeSclk(0),'1/001:00:001');checked.free();
 throws(()=>SclkKernel.parseNative(source.replace('SCLK01_OFFSETS','UNUSED'),-999),'SPICE(KERNELVARNOTFOUND)');
 for(const name of ['wgc-format','wgc-bounds','wgc-precision'])
 for(const line of (await load('tests/reference/wgc-gps-input/'+name+'.jsonl')).trim().split('\n')){
   const record=JSON.parse(line),q=JSON.parse(record.request);
   if(!record.results)continue;
   const rows=JSON.parse(record.results).rows;
   for(const [i,input] of q.times.entries()){
     const et=q.timeFormat==='WEEK_TOW'?c.wgcWeekTowToEt(input):new NaifEt(Number(input));
     eq(Object.is(c.formatWgcOutput(et,q.outputTimeSystem,q.outputTimeFormat,q.outputTimeCustomFormat),rows[i][1]),true,line);
   }
 }
 throws(()=>c.formatWgcOutput(new NaifEt(0),'TDB','CUSTOM','YYYY-MON-DD'),'UnsupportedPicture');
 const resetClock=new SclkKernel(await load('tests/kernels/synthetic_partition_reset.tsc'),-999);
 throws(()=>resetClock.nativeEtToSclk(new NaifEt(fromBits('bf1a36e2eb1c432d')),c),'SPICE(VALUEOUTOFRANGE)');
 const coefficientClock=new SclkKernel(await load('tests/reference/sclk-partition/coefficient-range.tsc'),-999);
 throws(()=>coefficientClock.nativeSclkToEt('1/001:00:001',c),'SPICE(VALUEOUTOFRANGE)');

 const clockGrid={mro,reset:resetClock,coeff:coefficientClock};
 for(const line of (await load('tests/reference/sclk-partition/et-error-grid.tsv')).trim().split(/\r?\n/).slice(1)){
   const [name,bitsText,expected]=line.split('\t');const clock=clockGrid[name];const et=new NaifEt(fromBits(bitsText));
   if(expected.startsWith('E:'))throws(()=>clock.nativeEtToSclk(et,c),expected.slice(2));
   else eq('S:'+clock.nativeEtToSclk(et,c),expected,line);
 }
 const tinyClock=new SclkKernel(await load('tests/reference/sclk-partition/tiny-rate.tsc'),-999);
 for(const et of [-1,1])throws(()=>tinyClock.nativeEtToSclk(new NaifEt(et),c),'SPICE(VALUEOUTOFRANGE)');
 tinyClock.free();

 const overflowClock=new SclkKernel(await load('tests/reference/sclk-partition/overflow-rate.tsc'),-777);
 eq(bits(overflowClock.nativeSclkToEt('1/001',c).seconds),'7fe1ccf385ebc89f');
 throws(()=>overflowClock.nativeSclkToEt('1/002',c),'NonFinite');
 throws(()=>overflowClock.ticksToEpoch(1,c),'EpochOutOfRange');
 overflowClock.free();

 const nanCases=JSON.parse(await load('tests/reference/sclk-partition/nan-finite-et/capture.json'));
 for(const row of nanCases.rows){
   const kernel=new SclkKernel(await load(`tests/reference/sclk-partition/nan-finite-et/${row.name}.tsc`),-777);
   if(row.outcome==='ERROR')throws(()=>kernel.nativeEtToSclk(new NaifEt(0),c),row.windows_result);
   else eq(kernel.nativeEtToSclk(new NaifEt(0),c),row.windows_result,row.name);
   kernel.free();
 }
 resetClock.free();coefficientClock.free();

 for(const line of (await load('tests/reference/sclk-partition/native.tsv')).trim().split(/\r?\n/).slice(1)){
   const [op,input,expected]=line.split('\t');
   if(expected.startsWith('E:')){throws(()=>op==='D'?mro.decodeNativeSclk(fromBits(input)):mro.encodeNativeSclk(input),expected.slice(2));}
   else if(op==='D')eq('S:'+mro.decodeNativeSclk(fromBits(input)),expected,line);
   else eq('T:'+bits(mro.encodeNativeSclk(input)),expected,line);
 }
 const state=new m.SclkStringContext();
 eq(mro.encodeNativeSclkWithContext('1/0.0',state),0);
 throws(()=>mro.encodeNativeSclkWithContext('1/UNKNOWN',state),'SPICE(INVALIDSCLKSTRING)');
 throws(()=>mro.encodeNativeSclkWithContext('1/.1',state),'SPICE(INVALIDSCLKSTRING)');
 eq(mro.encodeNativeSclkWithContext('1/0.0',state),0);
 eq(mro.encodeNativeSclkWithContext('1/.1',state),1);
 state.free();
 for(const name of ['week-tow-cases.tsv','week-tow-edge-cases.tsv','decimal-ties.tsv','decimal-adjacent.tsv','seeded-half-grid.tsv','independent-half-probe.tsv','nonfinite-inputs.tsv']){
   for(const line of (await load('tests/reference/wgc-gps/'+name)).trim().split(/\r?\n/).slice(1)){
     const [input,expected]=line.split('\t');eq(c.gpsSecondsToWeekTow(Number(input)),expected,line);
   }
 }

 for(const line of (await load('tests/reference/wgc-gps-input/grammar-unicode.tsv')).trim().split(/\r?\n/).slice(1)){
   const [hex,accepted,expected]=line.split('\t');const input=new TextDecoder('utf-8',{fatal:true}).decode(Uint8Array.from(hex.match(/../g),x=>parseInt(x,16)));
   if(accepted==='1')eq(bits(c.parseWgcWeekTow(input)),expected,line);else throws(()=>c.parseWgcWeekTow(input),'InvalidFormat');
 }
 for(const row of JSON.parse(await load('tests/reference/wgc-gps-input/grammar-matrix.json'))){
   const input=row.request.times[0];const accepted=row.created.status==='OK';
   if(accepted)c.parseWgcWeekTow(input);else throws(()=>c.parseWgcWeekTow(input),'InvalidFormat');
 }

 for(const file of ['gps-seconds-numeric.tsv','gps-numeric-rounding-grid.tsv','gps-signed-zero.tsv'])for(const line of (await load('tests/reference/wgc-gps-input/'+file)).trim().split(/\r?\n/).slice(1)){const [input,expected]=line.split('\t');eq(bits(c.etToWgcGpsDisplaySeconds(c.wgcGpsSecondsToEt(Number(input)))),expected,line);}
 for(const line of (await load('tests/reference/wgc-gps-input/week-seconds-seeded.tsv')).trim().split(/\r?\n/).slice(1)){
   const [input,expected]=line.split('\t');const et=c.wgcWeekTowToEt(input);
   eq(bits(c.etToWgcGpsDisplaySeconds(et)),expected,line);
 }

 const alternateContext=new TimeContext(await load('tests/reference/wgc-gps-input/altered-lsk.tls'));
 for(const line of (await load('tests/reference/wgc-gps-input/altered-lsk-doy-ymd.tsv')).trim().split(/\r?\n/).slice(1)){
   const [style,system,etBits,expected]=line.split('\t');const et=new NaifEt(fromBits(etBits));
   eq(style==='DOY'?alternateContext.etToWgcCalendarDoy(et,system):alternateContext.etToWgcCalendarYmd(et,system),expected,line);
 }
 alternateContext.free();

 for(const line of (await load('tests/reference/wgc-gps-input/review-wide.tsv')).trim().split(/\r?\n/).slice(1)){
   const [system,style,etBits,year,suffix]=line.split('\t');const et=new NaifEt(fromBits(etBits));
   const value=style==='DOY'?c.etToWgcCalendarDoy(et,system):c.etToWgcCalendarYmd(et,system);
   const sep=value.indexOf('-');const first=value.slice(0,sep);const actual=first.endsWith(' BC')?1-Number(first.slice(0,-3)):Number(first.replace(/ AD$/, ''));
   eq(actual,Number(year),line);eq(value.slice(sep+1),suffix,line);
 }
 const lskText=await load('src/naif0012.tls');const leapContexts=new Map([35,36,38,40,0,-100].map(n=>[String(n),new TimeContext(lskText.replace('37,   @2017-JAN-1',`${n}, @2017-JAN-1`))]));
 for(const line of (await load('tests/reference/wgc-gps-input/review-altered-leaps.tsv')).trim().split(/\r?\n/).slice(1)){
   const [offset,style,etBits,expected]=line.split('\t');const context=leapContexts.get(offset);const et=new NaifEt(fromBits(etBits));
   eq(style==='DOY'?context.etToWgcCalendarDoy(et,'UTC'):context.etToWgcCalendarYmd(et,'UTC'),expected,line);
 }
 for(const context of leapContexts.values())context.free();
 for(const line of (await load('tests/reference/wgc-gps-input/cspice-doy-seeded.tsv')).trim().split(/\r?\n/).slice(1)){const [system,etBits,expected]=line.split('\t');eq(c.etToWgcCalendarDoy(new NaifEt(fromBits(etBits)),system),expected,line);}
 for(const system of ['UTC','TDB','TT','GPS']){
   for(const line of (await load(`tests/reference/wgc-gps-input/${system.toLowerCase()}-ymd-epochs.tsv`)).trim().split(/\r?\n/).slice(1)){const [et,expected]=line.split('\t');eq(c.etToWgcCalendarYmd(new NaifEt(Number(et)),system),expected,line);}
   for(const suffix of ['seeded','epochs','leaps']){
     const data=await load(`tests/reference/wgc-gps-input/${system.toLowerCase()}-doy-${suffix}.tsv`);
     for(const line of data.trim().split(/\r?\n/).slice(1)){const [et,expected]=line.split('\t');eq(c.etToWgcCalendarDoy(new NaifEt(Number(et)),system),expected,line);}
   }
 }
 return {assertions:count,utcCount,maxUtcError,checkedUtcCount,sclkCount,dtdbCount,maxDtdbError,observerCount,coordinateCount,maxCoordinateError};
}
