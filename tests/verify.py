import base64
import hashlib
import json
import os
import re
import secrets
import sys
import tempfile
import time
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path

cfg = json.loads((Path(os.environ["LOCALAPPDATA"]) / "ComputerMCP" / "config.json").read_text("utf-8"))
issuer = cfg["issuer"]
base = issuer if "--public" in sys.argv else "http://127.0.0.1:18765"
admin = "http://127.0.0.1:18766"
redirect = "https://oauth-redirect.googleusercontent.com/r/computer-mcp-smoke-test"
headers = {"Accept": "application/json, text/event-stream", "MCP-Protocol-Version": "2025-11-25"}

class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *args, **kwargs):
        return None

opener = urllib.request.build_opener(urllib.request.ProxyHandler({}), NoRedirect())
def req(path, method="GET", data=None, h=None, form=False, root=base):
    h = dict(h or {})
    payload = None
    if data is not None:
        if form:
            h["Content-Type"] = "application/x-www-form-urlencoded"
            payload = urllib.parse.urlencode(data).encode()
        else:
            h["Content-Type"] = "application/json"
            payload = json.dumps(data).encode()
    request = urllib.request.Request(root + path, data=payload, headers=h, method=method)
    try:
        response = opener.open(request, timeout=30)
    except urllib.error.HTTPError as e:
        response = e
    with response:
        raw = response.read()
        try:
            value = json.loads(raw)
        except (ValueError, UnicodeError):
            value = raw.decode("utf-8", "replace")
        return response.status, response.headers, value

assert req("/health")[2]["status"] == "ok"
assert req("/.well-known/oauth-authorization-server")[2]["issuer"] == issuer
assert req("/.well-known/oauth-protected-resource/mcp")[2]["resource"] == issuer + "/mcp"
assert req("/api/config", root=base)[0] == 404
assert req("/api/config", root=admin)[0] == 200
assert req("/api/config", "PUT", {"instructions":""}, root=admin)[0] == 403
status,hh,_=req("/mcp","POST",{"jsonrpc":"2.0","id":1,"method":"tools/list"},headers)
assert status==401 and "resource_metadata=" in hh["WWW-Authenticate"]
assert req("/register","POST",{"redirect_uris":["https://oauth-redirect.googleusercontent.com.evil.example/r/test"]})[0]==400
status,_,client=req("/register","POST",{"redirect_uris":[redirect],"token_endpoint_auth_method":"client_secret_post","grant_types":["authorization_code","refresh_token"]})
assert status==201, client
auth={"client_id":client["client_id"],"client_secret":client["client_secret"]}
verifier=secrets.token_urlsafe(48)
challenge=base64.urlsafe_b64encode(hashlib.sha256(verifier.encode()).digest()).decode().rstrip("=")
p={"client_id":auth["client_id"],"redirect_uri":redirect,"response_type":"code","code_challenge":challenge,"code_challenge_method":"S256","resource":issuer+"/mcp","scope":"mcp","state":"smoke"}
def authorize(params):
    return req("/authorize?"+urllib.parse.urlencode(params))
assert authorize({**p,"code_challenge_method":"plain"})[0]==400
assert authorize({**p,"redirect_uri":redirect+"x"})[0]==400
status,hh,page=authorize(p)
assert status==200 and "form-action" not in hh["Content-Security-Policy"]
nonce=re.search(r'name="nonce" value="([^"]+)"',page).group(1)
assert "Secure" in hh["Set-Cookie"] and "HttpOnly" in hh["Set-Cookie"]
data={"nonce":nonce,"passphrase":cfg["passphrase"]}
assert req("/authorize","POST",data,{"Origin":issuer},True)[0]==403
assert req("/authorize","POST",data,{"Origin":"https://evil.example","Cookie":"oauth_consent="+nonce},True)[0]==403
h={"Origin":"null","Cookie":"oauth_consent="+nonce}
assert "Incorrect passphrase" in req("/authorize","POST",{**data,"passphrase":"wrong"},h,True)[2]
status,hh,_=req("/authorize","POST",data,h,True)
assert status==303
dest=urllib.parse.urlsplit(hh["Location"])
assert dest.scheme+"://"+dest.netloc+dest.path==redirect
query=urllib.parse.parse_qs(dest.query)
assert query["state"]==["smoke"]
exchange={**auth,"grant_type":"authorization_code","code":query["code"][0],"redirect_uri":redirect,"code_verifier":verifier,"resource":issuer+"/mcp"}
assert req("/token","POST",{**exchange,"code_verifier":secrets.token_urlsafe(48)},form=True)[0]==400
status,_,tokens=req("/token","POST",exchange,form=True)
assert status==200,tokens
assert req("/token","POST",exchange,form=True)[0]==400
h={**headers,"Authorization":"Bearer "+tokens["access_token"]}
def rpc(method,params=None):
    obj={"jsonrpc":"2.0","id":1,"method":method}
    if params is not None:obj["params"]=params
    status,_,body=req("/mcp","POST",obj,h)
    assert status==200,(status,body)
    assert "error" not in body,body
    return body["result"]
def call(name,**params):
    r=rpc("tools/call",{"name":name,"arguments":params})
    assert not r.get("isError"),(name,r)
    value=r["content"][0]["text"]
    try:return json.loads(value)
    except ValueError:return value
init=rpc("initialize",{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"smoke","version":"1"}})
assert init["instructions"]==cfg["instructions"]
admin_h={"Origin":admin,"X-Computer-MCP":"1"}
try:
    assert req("/api/config","PUT",{"instructions":"SMOKE_INSTRUCTIONS","disabled":["get_config"]},admin_h,root=admin)[0]==200
    assert rpc("initialize",{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"smoke","version":"1"}})["instructions"]=="SMOKE_INSTRUCTIONS"
    assert "get_config" not in {t["name"] for t in rpc("tools/list")["tools"]}
    assert rpc("tools/call",{"name":"get_config","arguments":{}})["isError"]
finally:
    assert req("/api/config","PUT",{"instructions":cfg["instructions"],"disabled":cfg["disabled"]},admin_h,root=admin)[0]==200
assert req("/mcp","POST",{"jsonrpc":"2.0","method":"notifications/initialized"},h)[0]==202
catalog={t["name"]:t for t in rpc("tools/list")["tools"]}
assert len(catalog)>=24,catalog.keys()
with tempfile.TemporaryDirectory() as tmp:
    d=Path(tmp)/"sub";p=d/"test.txt";dst=d/"moved.txt"
    call("create_directory",path=str(d))
    call("write_file",path=str(p),content="hello")
    assert call("read_file",path=str(p))["content"]=="hello"
    call("edit_file",path=str(p),old_text="hello",new_text="world")
    assert call("read_multiple_files",paths=[str(p)])[0]["content"]=="world"
    assert call("get_file_info",path=str(p))["size"]==5
    call("move_file",source=str(p),destination=str(dst))
    assert any(e["relative"]=="moved.txt" for e in call("list_directory",path=str(d)))
    assert call("search_files",path=tmp,pattern="world",content_search=True)["total_found"]==1
    sid=call("start_search",path=tmp,pattern="moved")["search_id"]
    for _ in range(30):
        page=call("get_more_search_results",search_id=sid)
        if page["status"]!="running":break
        time.sleep(.1)
    assert page["total_found"]==1,page
    assert any(x["search_id"]==sid for x in call("list_searches"))
    call("stop_search",search_id=sid)
    doc=d/"test.docx"
    call("write_file",path=str(doc),content="Hello document")
    assert "Hello document" in call("read_file",path=str(doc))["content"]
    call("edit_file",path=str(doc),encoding="xml",old_text="Hello document",new_text="Edited document")
    assert "Edited document" in call("read_file",path=str(doc))["content"]
    call("write_file",path=str(doc),content="Append paragraph",append=True)
    assert "Append paragraph" in call("read_file",path=str(doc))["content"]
    sheet=d/"test.xlsx"
    call("write_file",path=str(sheet),content=json.dumps([["x",7],[True,"日本語"]]),sheet="Data")
    assert call("read_file",path=str(sheet),sheet="Data",range="A1:B2")["rows"]==[["x",7],[True,"日本語"]]
    image=d/"test.png"
    call("write_file",path=str(image),content="iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+aJ8sAAAAASUVORK5CYII=",encoding="base64")
    image_result=rpc("tools/call",{"name":"read_file","arguments":{"path":str(image)}})
    assert any(c["type"]=="image" and c["mimeType"]=="image/png" for c in image_result["content"]),image_result
    pdf=d/"a.pdf"
    call("write_pdf",path=str(pdf),content="Computer MCP PDF smoke test")
    assert "Computer MCP PDF smoke test" in call("read_file",path=str(pdf))["content"]
    call("write_pdf",path=str(pdf),content="Second page",append=True)
    assert "Second page" in call("read_file",path=str(pdf))["content"]
    assert "SMOKE_OK" in call("shell",command="Write-Output SMOKE_OK",cwd=tmp)["output"]
    session=call("start_process",command='$x=[Console]::ReadLine(); Write-Output ("INPUT:"+$x)',cwd=tmp,wait_ms=100)
    s=session["session_id"]
    out=call("interact_with_process",session_id=s,input="abc",wait_ms=1000)
    for _ in range(20):
        out=call("read_process_output",session_id=s,offset=0,wait_ms=100)
        if "INPUT:abc" in out["output"]:break
        time.sleep(.1)
    assert "INPUT:abc" in out["output"],out
    assert any(x["session_id"]==s for x in call("list_sessions"))
    terminal=call("start_process",command="Write-Output CONPTY_OK",cwd=tmp,terminal=True,wait_ms=300)
    for _ in range(30):
        out=call("read_process_output",session_id=terminal["session_id"],wait_ms=100)
        if "CONPTY_OK" in out["output"]:break
        time.sleep(.1)
    if "CONPTY_OK" not in out["output"]:
        call("force_terminate",session_id=terminal["session_id"])
        raise AssertionError(out)
    for _ in range(30):
        out=call("read_process_output",session_id=terminal["session_id"],wait_ms=100)
        if out["status"]["state"]!="running":break
        time.sleep(.1)
    assert out["status"]["state"]=="exited",out
    s=call("start_process",command="Start-Sleep -Seconds 60",cwd=tmp,wait_ms=0)
    call("force_terminate",session_id=s["session_id"])
    s=call("start_process",command="Start-Sleep -Seconds 60",cwd=tmp,wait_ms=0)
    call("kill_process",pid=s["pid"])
    assert "Image Name" not in call("list_processes") or isinstance(call("list_processes"),str)
    assert call("get_config")["protocol"]=="2025-11-25"
    assert call("get_recent_tool_calls")
    assert call("get_usage_stats")
refresh={**auth,"grant_type":"refresh_token","refresh_token":tokens["refresh_token"],"resource":issuer+"/mcp"}
status,_,new=req("/token","POST",refresh,form=True)
assert status==200,new
assert req("/token","POST",refresh,form=True)[0]==400
h["Authorization"]="Bearer "+new["access_token"]
assert rpc("tools/list")["tools"]
for tok in (tokens["access_token"],new["access_token"],new["refresh_token"]):
    assert req("/revoke","POST",{**auth,"token":tok},form=True)[0]==200
assert req("/mcp","POST",{"jsonrpc":"2.0","id":1,"method":"tools/list"},h)[0]==401
assert req("/api/events",root=admin)[2]
assert req("/api/clients/"+auth["client_id"]+"/revoke","POST",{},admin_h,root=admin)[0]==200
print(f"PASS: {base} OAuth, initialize.instructions, {len(catalog)} tools, file/PDF/search/process sessions, refresh/revoke, local-only admin, activity")
