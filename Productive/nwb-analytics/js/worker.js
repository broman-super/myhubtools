importScripts('engine.js');
self.onmessage=e=>{try{self.postMessage({result:NWB.normalize(e.data.matrix,e.data.name)})}catch(error){self.postMessage({error:error.message})}};
