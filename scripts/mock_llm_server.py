"""本地 OpenAI 兼容 mock 服务（仅用于开发自测）。

用途：在没有真实 LLM 密钥的情况下，验证 QuantAgent 的
「三 Agent 并行研判 → 聚合决策」链路是否连通。

用法：
    python scripts/mock_llm_server.py --port 8765

然后另开一个终端：
    QUANTAGENT_LLM_KEY=test-key \
    QUANTAGENT_LLM_BASE_URL=http://127.0.0.1:8765/v1 \
    target/debug/quantagent.exe agent sh600519

纪律：本文件只做自测桩，不参与打包、不被业务代码引用。
"""

import argparse
import json
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

# 三个 Agent 的模拟输出（按提示词里出现的角色关键词区分）
BULL = {
    "symbol": "sh600519",
    "side": "Buy",
    "target_weight": 0.15,
    "reasoning": "ma_5 上穿 ma_20，rsi_14 为 58.2，动量转强",
    "cited_metrics": ["ma_5", "ma_20", "rsi_14"],
    "confidence": 0.72,
}

BEAR = {
    "symbol": "sh600519",
    "side": "Hold",
    "target_weight": 0.0,
    "reasoning": "rsi_14 为 58.2 接近超买区，volatility_20 抬升，不宜追高",
    "cited_metrics": ["rsi_14", "volatility_20"],
    "confidence": 0.40,
}

RISK = {
    "symbol": "sh600519",
    "side": "Hold",
    "target_weight": 0.0,
    "reasoning": "volatility_20 为 0.0421 处于高位，风险收益比不佳",
    "cited_metrics": ["volatility_20"],
    "confidence": 0.50,
}


def pick_intent(prompt_text: str) -> dict:
    """按提示词内容判断是哪个 Agent（顺序敏感：风控先判）。"""
    if "风控" in prompt_text or "risk" in prompt_text.lower():
        return RISK
    if "多头" in prompt_text or "bull" in prompt_text.lower():
        return BULL
    return BEAR


class Handler(BaseHTTPRequestHandler):
    def do_POST(self):  # noqa: N802 (http.server 要求的命名)
        length = int(self.headers.get("Content-Length", "0"))
        raw = self.rfile.read(length) if length else b"{}"
        try:
            req = json.loads(raw.decode("utf-8"))
        except json.JSONDecodeError:
            req = {}

        # 拼出全部消息文本用于角色判定
        msgs = req.get("messages") or []
        text = " ".join(str(m.get("content", "")) for m in msgs)
        intent = pick_intent(text)

        body = {
            "id": "mock-1",
            "object": "chat.completion",
            "model": req.get("model", "mock-model"),
            "choices": [
                {
                    "index": 0,
                    "message": {
                        "role": "assistant",
                        "content": json.dumps(intent, ensure_ascii=False),
                    },
                    "finish_reason": "stop",
                }
            ],
            "usage": {"prompt_tokens": 10, "completion_tokens": 20, "total_tokens": 30},
        }
        data = json.dumps(body, ensure_ascii=False).encode("utf-8")
        self.send_response(200)
        self.send_header("Content-Type", "application/json; charset=utf-8")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def log_message(self, fmt, *args):  # 安静一点，只打角色
        print(f"[mock] {fmt % args}")


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--port", type=int, default=8765)
    args = ap.parse_args()
    server = ThreadingHTTPServer(("127.0.0.1", args.port), Handler)
    print(f"mock LLM 已启动：http://127.0.0.1:{args.port}/v1")
    server.serve_forever()


if __name__ == "__main__":
    main()
