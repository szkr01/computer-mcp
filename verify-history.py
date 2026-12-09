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
redirect = "https://oauth-redirect.googleusercontent.com/r/computer-mcp-history-test"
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
try:
    rpc("initialize",{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"history-test","version":"1"}})
    assert req("/api/history",root=base)[0]==404
    assert req("/api/analytics",root=base)[0]==404
    png=base64.b64decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+aJ8sAAAAASUVORK5CYII=")
    with tempfile.TemporaryDirectory() as tmp:
        image=Path(tmp)/("history-preview-"+secrets.token_hex(6)+".png")
        image.write_bytes(png)
        r=rpc("tools/call",{"name":"read_file","arguments":{"path":str(image)}})
        assert any(c["type"]=="image" for c in r["content"]),r
        data=req("/api/history?kind=tool&"+urllib.parse.urlencode({"q":image.name}),root=admin)[2]
        event=next(e for e in data["events"] if e["name"]=="read_file")
        detail=req("/api/history/"+str(event["id"]),root=admin)[2]
        assert len(detail["artifacts"])==1
        assert any(e["id"]==event["id"] for e in req("/api/history?"+urllib.parse.urlencode({"q":str(image.parent)}),root=admin)[2]["events"])
        artifact=detail["artifacts"][0]
        assert artifact["mime"]=="image/png" and artifact["bytes"]==len(png)
    path="/api/artifacts/"+str(event["id"])+"/"+str(artifact["index"])
    with opener.open(admin+path) as response:
        assert response.headers["Content-Type"]=="image/png" and response.read()==png
    assert req(path,root=base)[0]==404
    catalog={t["name"]:t for t in rpc("tools/list")["tools"]}
    assert "take_screenshot" in catalog
    assert rpc("tools/call",{"name":"take_screenshot","arguments":{"display":"invalid"}})["isError"]
    for display in ("all","primary"):
        r=rpc("tools/call",{"name":"take_screenshot","arguments":{} if display=="all" else {"display":display}})
        assert not r.get("isError"), r["content"][0]["text"]
        meta=json.loads(r["content"][0]["text"])
        shot=next(c for c in r["content"] if c["type"]=="image")
        data=base64.b64decode(shot["data"],validate=True)
        assert shot["mimeType"]=="image/png" and data[:8]==b"\x89PNG\r\n\x1a\n"
        dimensions=(int.from_bytes(data[16:20],"big"),int.from_bytes(data[20:24],"big"))
        assert dimensions==(meta["width"],meta["height"]) and min(dimensions)>0
        assert meta["display"]==display and meta["bytes"]==len(data)
        events=req("/api/history?kind=tool&q=take_screenshot&status=success&limit=1",root=admin)[2]["events"]
        event_id=events[0]["id"]
        detail=req("/api/history/"+str(event_id),root=admin)[2]
        assert detail["artifacts"][0]["bytes"]==len(data)
        path="/api/artifacts/"+str(event_id)+"/0"
        with opener.open(admin+path) as response:
            assert response.headers["Content-Type"]=="image/png" and response.read()==data
        assert req(path,root=base)[0]==404
        print(f"PASS: {display} screenshot {dimensions[0]}x{dimensions[1]}, {len(data)} bytes, persistent private artifact")
    timeline=req("/api/timeline",root=admin)[2]
    assert timeline["events"] and timeline["to"]>timeline["from"]
    assert any(e["id"]==event["id"] for e in timeline["events"])
    assert all(a["started"]<=b["started"] for a,b in zip(timeline["events"],timeline["events"][1:]))
    stats=req("/api/analytics?tz=540",root=admin)[2]
    assert stats["tools"]["calls"]>0 and stats["folder_count"]>0 and len(stats["hours"])==24
    assert sum(d["calls"] for d in stats["days"])==stats["tools"]["calls"]
    assert sum(stats["hours"])==stats["tools"]["calls"]
    print("PASS: persistent image artifact after source deletion, private endpoints, individual timeline events, consistent analytics")
finally:
    assert req("/api/clients/"+auth["client_id"]+"/revoke","POST",h={"Origin":admin,"X-Computer-MCP":"1"},root=admin)[0]==200