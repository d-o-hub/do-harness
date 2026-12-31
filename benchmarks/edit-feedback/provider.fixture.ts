// Test only. Loads in the disposable workspace created by hosts.mjs.
export default function fake(pi) {
  let first = true;
  const cost = { input: 0, output: 0, cacheRead: 0, cacheWrite: 0 };
  pi.registerProvider("fixture", {
    baseUrl: "https://fixture.invalid",
    apiKey: "unused",
    api: "fixture-api",
    models: [
      {
        id: "fixture",
        name: "fixture",
        reasoning: false,
        input: ["text"],
        cost,
        contextWindow: 128000,
        maxTokens: 4000,
      },
    ],
    streamSimple(model) {
      const call = first;
      first = false;
      const content = call
        ? [
            {
              type: "toolCall",
              id: "call_123456789",
              name: "write",
              arguments: { path: "src/new.txt", content: "x\n".repeat(501) },
            },
          ]
        : [{ type: "text", text: "finished" }];
      const message = {
        role: "assistant",
        api: model.api,
        provider: model.provider,
        model: model.id,
        content,
        usage: { ...cost, totalTokens: 0, cost: { ...cost, total: 0 } },
        stopReason: call ? "toolUse" : "stop",
        timestamp: Date.now(),
      };
      return {
        async *[Symbol.asyncIterator]() {
          yield { type: "start", partial: { ...message, content: [] } };
          if (call) {
            yield { type: "toolcall_start", contentIndex: 0, partial: message };
            yield {
              type: "toolcall_delta",
              contentIndex: 0,
              delta: JSON.stringify(content[0].arguments),
              partial: message,
            };
            yield { type: "toolcall_end", contentIndex: 0, toolCall: content[0], partial: message };
          }
          yield { type: "done", message, reason: message.stopReason };
        },
        async result() {
          return message;
        },
      };
    },
  });
}
