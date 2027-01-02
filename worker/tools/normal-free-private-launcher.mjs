// Private native launcher bridge. The reviewed PowerShell entry validates ACL
// and supplies credentials over stdin. Never argv, environment, or disk.
import {readFile,lstat,realpath} from "node:fs/promises";
import {join} from "node:path";
import {dispatchReviewedNormalTrial} from "./normal-free-trial-controller.mjs";
import {privateScratch} from "./one-shot-caller-journal.mjs";
const exact=(o,keys)=>o!==null&&typeof o==="object"&&!Array.isArray(o)&&
  Object.keys(o).length===keys.length&&keys.every(k=>Object.hasOwn(o,k));
const hex=s=>typeof s==="string"&&/^[0-9a-f]{64}$/.test(s);
async function boundedInput(stream,cap){
  const parts=[];let size=0;
  for await(const v of stream){const chunk=Buffer.from(v);size+=chunk.length;if(size>cap)throw Error("INPUT");parts.push(chunk);}
  const bytes=Buffer.concat(parts,size);
  try{return new TextDecoder("utf-8",{fatal:true}).decode(bytes);}
  finally{bytes.fill(0);for(const part of parts)part.fill(0);}
}
async function main(){
  if(process.argv.length!==3||process.argv[2]!=="AUTHORIZED_ND466_NORMAL_TRIAL_V1")throw Error("OFF");
  const raw=await boundedInput(process.stdin,16384),secret=JSON.parse(raw);
  if(!exact(secret,["directory","binding_sha256","api_token","internal_bearer"])||
    !hex(secret.binding_sha256)||typeof secret.api_token!=="string"||typeof secret.internal_bearer!=="string")
    throw Error("CUSTODY");
  const directory=await privateScratch(secret.directory),path=join(directory,"reviewed-controller-packet.json");
  const stat=await lstat(path);
  if(!stat.isFile()||stat.isSymbolicLink()||stat.size<2||stat.size>16384||await realpath(path)!==path)
    throw Error("PACKET");
  const packetRaw=new TextDecoder("utf-8",{fatal:true}).decode(await readFile(path));
  const packet=JSON.parse(packetRaw);
  if(JSON.stringify(packet)!==packetRaw||!exact(packet,["accountId","binding","expectedBindingSha256",
    "approvedPolicySha256","controlRaw","planReceiptRaw","planReceiptSignature"])||
    packet.expectedBindingSha256!==secret.binding_sha256)
    throw Error("PACKET");
  const result=await dispatchReviewedNormalTrial({mode:process.argv[2],directory,binding:packet.binding,
    expectedBindingSha256:packet.expectedBindingSha256,approvedPolicySha256:packet.approvedPolicySha256,
    accountId:packet.accountId,scopedApiToken:secret.api_token,internalSecret:secret.internal_bearer,
    controlRaw:packet.controlRaw,planReceiptRaw:packet.planReceiptRaw,planReceiptSignature:packet.planReceiptSignature});
  // Only already-validated terminal metadata; no draft text, credential, or body.
  console.log(JSON.stringify(result));
}
main().catch(()=>{console.error("NORMAL_PRIVATE_LAUNCHER_HOLD_NO_RETRY");process.exitCode=1;});
