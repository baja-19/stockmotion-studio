import { basicSetup } from 'codemirror';
import { EditorView, Decoration } from '@codemirror/view';
import { StateEffect, StateField } from '@codemirror/state';
import { html } from '@codemirror/lang-html';
import { oneDark } from '@codemirror/theme-one-dark';

const setLine = StateEffect.define();
const errorLine = StateField.define({
  create: () => Decoration.none,
  update(value, tr) {
    value = value.map(tr.changes);
    for (const e of tr.effects) if (e.is(setLine)) value = e.value > 0 && e.value <= tr.state.doc.lines ? Decoration.set([Decoration.line({ class: 'cm-errline' }).range(tr.state.doc.line(e.value).from)]) : Decoration.none;
    return value;
  },
  provide: (f) => EditorView.decorations.from(f),
});
let view, silent = false;
window.Editor = {
  init(parent, onChange) {
    view = new EditorView({ parent, extensions: [basicSetup, html(), oneDark, errorLine, EditorView.updateListener.of((u) => { if (u.docChanged && !silent) onChange(u.state.doc.toString()); })] });
  },
  set(text) {
    if (view.state.doc.toString() === text) return;
    silent = true; view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: text } }); silent = false;
  },
  mark(line) { view.dispatch({ effects: setLine.of(line) }); },
};
