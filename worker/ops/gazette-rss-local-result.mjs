// Closed, nonsecret terminal telemetry for future supervised local sessions.
// Never include runtime exception text, candidate values, URLs or body hashes.
const phases=new Set(["journal","reservation","transport","response","parser","screen","receipt","review","disposal"]);
const codePhase=Object.freeze({
 controller_unavailable:"journal",missing_trusted_plan:"journal",plan_invalid:"journal",
 plan_policy_checkpoint_invalid:"journal",local_draft_scope:"journal",journal_hold:"journal",
 reservation_uncertain:"reservation",reservation_rejected_or_uncertain:"reservation",
 expired_after_reservation:"reservation",transport_uncertain:"transport",
 redirect_or_unexpected_response:"response",authorization:"response",rate:"response",
 unapproved_304:"response",unexpected_304_body:"response",unexpected_status:"response",
 content_type:"response",unexpected_content_encoding:"response",body_size:"response",
 body_invalid:"response",xml_external_entity:"response",parser_error:"parser",
 parser_hold:"parser",no_eligible_candidate:"screen",metadata_shape:"parser",
 metadata_size:"parser",metadata_duplicate:"parser",completion_uncertain:"receipt",
 no_committed_volatile_candidates:"receipt",disposal_uncertain:"disposal"
});
const hex=s=>typeof s==="string"&&/^[0-9a-f]{64}$/u.test(s);
export function localTerminalRecord({markerSha,phase,reason,parserReason,finishedAt,disposed}){
 if(!hex(markerSha)||!Number.isSafeInteger(finishedAt)||finishedAt<0)throw Error("terminal_scope");
 const last=phases.has(phase)?phase:"journal";
 let safe=reason;
 if(safe==="parser_error"&&(parserReason==="parser_hold"||parserReason==="no_eligible_candidate"))safe=parserReason;
 const success=safe==="metadata_only"&&disposed===true;
 if(safe==="metadata_only"&&!success)safe="disposal_uncertain";
 if(!success&&(typeof safe!=="string"||(safe!=="timeout"&&!Object.hasOwn(codePhase,safe))))safe="unknown_local_hold";
 const terminalPhase=success?"disposal":safe==="timeout"||safe==="unknown_local_hold"?last:codePhase[safe];
 return Object.freeze({schema:1,marker_sha256:markerSha,status:success?"DISPOSED":"HOLD",
  phase:terminalPhase,reason:success?"metadata_only":safe,finished_at_utc:finishedAt});
}
