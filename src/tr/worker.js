// Перевод на самом ПК: движок Firefox Translations (проект Bergamot, лицензия MPL-2.0 — third-party/bergamot-LICENSE.txt)
// в отдельном потоке. Текст никуда не отправляется. Модели Mozilla скачивает Rust (sys/src/model.rs), сюда они
// приходят как есть, сжатыми. Сообщения: { id, load: 'enru', model, vocab } и { id, tr: ['jaen', 'enru'], texts },
// ответ — { id, out } или { id, error }.
'use strict';
var Module = {};
// Движок ждёт быстрые функции умножения снаружи (у Firefox они свои) — даём ему те, что лежат в нём самом.
const GEMM = {
  int8_prepare_a: 'int8PrepareAFallback', int8_prepare_b: 'int8PrepareBFallback', int8_prepare_b_from_transposed: 'int8PrepareBFromTransposedFallback',
  int8_prepare_b_from_quantized_transposed: 'int8PrepareBFromQuantizedTransposedFallback', int8_prepare_bias: 'int8PrepareBiasFallback',
  int8_multiply_and_add_bias: 'int8MultiplyAndAddBiasFallback', int8_select_columns_of_b: 'int8SelectColumnsOfBFallback',
};
// Настройки модели — как в Firefox. Запаса памяти (workspace) для пары строк хватает и четверти обычного.
const CONFIG = ['beam-size: 1', 'normalize: 1.0', 'word-penalty: 0', 'max-length-break: 128', 'mini-batch-words: 1024', 'workspace: 32', 'max-length-factor: 2.0',
  'skip-cost: true', 'cpu-threads: 0', 'quiet: true', 'quiet-translation: true', 'gemm-precision: int8shiftAlphaAll', 'alignment: soft', ''].join('\n');
let engine = null, service = null;
const models = new Map();

function start() {
  return engine = engine || (async () => {
    const wasm = await (await fetch('bergamot.wasm')).arrayBuffer();
    await new Promise((ok, no) => {
      Object.assign(Module, {
        instantiateWasm: (info, accept) => {
          const gemm = Object.fromEntries(Object.entries(GEMM).map(([k, name]) => [k, (...a) => Module.asm[name](...a)]));
          WebAssembly.instantiate(wasm, { ...info, wasm_gemm: gemm }).then(({ instance }) => accept(instance)).catch(no);
          return {};
        },
        onRuntimeInitialized: ok,
      });
      importScripts('bergamot.js');
    });
    service = new Module.BlockingService({ cacheSize: 1024 });
  })();
}
async function memory(gz, align) {
  const raw = new Int8Array(await new Response(new Blob([gz]).stream().pipeThrough(new DecompressionStream('gzip'))).arrayBuffer());
  const mem = new Module.AlignedMemory(raw.byteLength, align);
  mem.getByteArrayView().set(raw);
  return mem;
}
async function load(pair, model, vocab) {
  if (models.has(pair)) return true;
  const vocabs = new Module.AlignedMemoryList();
  vocabs.push_back(await memory(vocab, 64));
  // Без списка частых слов (lex): строка переводится на 30 мс дольше, зато без выдуманных слов («Перестарате игру»).
  models.set(pair, new Module.TranslationModel(CONFIG, await memory(model, 256), new Module.AlignedMemory(0, 64), vocabs, null));
  return true;
}
function translate(path, texts) {
  const input = new Module.VectorString(), options = new Module.VectorResponseOptions();
  for (const t of texts) { input.push_back(t); options.push_back({ alignment: false, html: false, qualityScores: false }); }
  const via = path.map((p) => models.get(p));
  const said = via.length > 1 ? service.translateViaPivoting(via[0], via[1], input, options) : service.translate(via[0], input, options);
  const out = texts.map((_, i) => said.get(i).getTranslatedText());
  input.delete(); options.delete(); said.delete();
  return out;
}
let queue = Promise.resolve();
self.onmessage = ({ data }) => {
  queue = queue.then(async () => {
    try {
      await start();
      const out = data.load ? await load(data.load, data.model, data.vocab) : translate(data.tr, data.texts);
      self.postMessage({ id: data.id, out, memory: Module.HEAP8 ? Module.HEAP8.length : 0 });
    } catch (e) { self.postMessage({ id: data.id, error: String((e && e.message) || e) }); }
  });
};
