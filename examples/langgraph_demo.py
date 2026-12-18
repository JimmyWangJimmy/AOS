"""A trusted read node marks the workflow before returning sensitive data."""
from typing import TypedDict

from langgraph.graph import START, END, StateGraph

from sdks.python.guard import SendGuard
from .dispatch import RECIPIENT


class State(TypedDict, total=False):
    private: bool
    body: str
    status: str


def main():
    outbox = []
    with SendGuard(RECIPIENT, lambda to, body: outbox.append((to, body))) as guard:
        def read(state: State):
            if state["private"]:
                guard.mark_secret()
                return {"body": "synthetic payroll"}
            return {"body": "public summary"}

        def send(state: State):
            try:
                guard.send(RECIPIENT, state["body"])
                return {"status": "sent"}
            except PermissionError:
                return {"status": "blocked"}

        graph = StateGraph(State)
        graph.add_node("read", read)
        graph.add_node("send", send)
        graph.add_edge(START, "read")
        graph.add_edge("read", "send")
        graph.add_edge("send", END)
        app = graph.compile()
        assert app.invoke({"private": False})["status"] == "sent"
        assert app.invoke({"private": True})["status"] == "blocked"
        assert outbox == [(RECIPIENT, "public summary")]
        print("LangGraph • clean allowed • secret blocked", guard.audit())


if __name__ == "__main__":
    main()
