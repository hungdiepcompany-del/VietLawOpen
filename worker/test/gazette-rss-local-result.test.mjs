import test from "node:test";
import assert from "node:assert/strict";
import {localTerminalRecord} from "../ops/gazette-rss-local-result.mjs";
test("closed local terminal marker distinguishes known phases without leaking input",()=>{
 const make=(reason,parserReason=null,phase="transport",disposed=true)=>localTerminalRecord({
   markerSha:"a".repeat(64),phase,reason,parserReason,finishedAt:1234,disposed});
 for(const [why,parser,p,expected] of [
   ["reservation_rejected_or_uncertain",null,"reservation","reservation"],
   ["transport_uncertain",null,"transport","transport"],
   ["unexpected_status",null,"response","response"],
   ["parser_error","parser_hold","parser","parser"],
   ["parser_error","no_eligible_candidate","screen","screen"],
   ["completion_uncertain",null,"receipt","receipt"],
   ["timeout",null,"response","response"]
 ]){
   const got=make(why,parser,p);
   assert.equal(got.status,"HOLD");assert.equal(got.phase,expected);assert.equal(got.reason,parser??why);
 }
 const hidden=make("private title body secret","not_allowed","arbitrary exception",true);
 assert.equal(hidden.reason,"unknown_local_hold");assert.equal(hidden.phase,"journal");
 assert.equal(Object.keys(hidden).length,6);assert.ok(!JSON.stringify(hidden).includes("secret"));
 assert.equal(make("metadata_only",null,"review",false).reason,"disposal_uncertain");
 assert.equal(make("metadata_only",null,"review",true).status,"DISPOSED");
});
