"""Live view of the backend: each reading as it arrives, its batch, and alerts
when the meter goes silent. Needs only the Python standard library.

    python3 onchain/scripts/watch-readings.py
"""
import json
import time
import urllib.request
from datetime import datetime

API = "http://localhost:8787/api"


def get(path):
    return json.load(urllib.request.urlopen(API + path, timeout=3))


last_id = 0
last_batch = None
silent_warned = False
print("id     hora      evento      V       A      W       kWh     status")
while True:
    try:
        for r in sorted(get("/readings?limit=30"), key=lambda r: r["id"]):
            if r["id"] <= last_id:
                continue
            last_id = r["id"]
            h = datetime.fromtimestamp(r["ts"]).strftime("%H:%M:%S")
            src = "" if r["ts_source"] == "device" else " (hora do servidor)"
            if r["power_w"] is None:
                print(f"{r['id']:<6} {h}  {r['event']:<11} {r['device_id']}{src}")
            else:
                st = r["status"] + (f" ({r['reject_reason']})" if r["reject_reason"] else "")
                print(f"{r['id']:<6} {h}  {r['event']:<11} {r['voltage_v']:<7} {r['current_a']:<6} "
                      f"{r['power_w']:<7} {r['energy_kwh']:<7} {st}{src}")
        bs = get("/batches?limit=1")
        if bs and bs[0]["id"] != last_batch:
            b = bs[0]
            if last_batch is not None:
                print(f"====== LOTE #{b['chain_index']} ON-CHAIN: {b['reading_count']} leituras, "
                      f"{b['energy_mwh']} mWh, root {b['merkle_root'][:16]}...  tx {b['tx_sig'][:20]}...")
            last_batch = b["id"]
        devs = get("/devices")
        offline = [d["device_id"] for d in devs if not d["online"]]
        if offline and not silent_warned:
            print(f"!!!!!! SEM LEITURAS HA MAIS DE 15 s: {', '.join(offline)}")
            silent_warned = True
        elif not offline:
            silent_warned = False
    except Exception as e:
        print(f"[{datetime.now():%H:%M:%S}] API do backend fora do ar: {e}")
    time.sleep(2)
