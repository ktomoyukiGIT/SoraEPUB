import { SearchQuery, setSearchQuery } from '@codemirror/search';
import { EditorView } from '@codemirror/view';
export function searchController(view: EditorView, host: HTMLElement) {
    let revision = 0,
        timer: any,
        results: { from: number; to: number }[] = [],
        matchedDoc: any = null,
        key = '',
        ready: Promise<boolean> = Promise.resolve(false);
    const report = document.createElement('p');
    report.id = 'search-result';
    report.setAttribute('role', 'status');
    host.append(report);
    function query() {
        const el = (n: string) => host.querySelector(`[name="${n}"]`) as HTMLInputElement | null;
        return new SearchQuery({
            search: el('search')?.value || '',
            replace: el('replace')?.value || '',
            caseSensitive: el('case')?.checked,
            regexp: el('re')?.checked,
            wholeWord: el('word')?.checked,
        });
    }
    async function scan() {
        const q = query(),
            doc = view.state.doc,
            k = JSON.stringify([q.search, q.caseSensitive, q.regexp, q.wholeWord]);
        view.dispatch({ effects: setSearchQuery.of(q) });
        if (doc === matchedDoc && key === k) return true;
        const current = ++revision;
        results = [];
        report.textContent = !q.search
            ? '検索語を入力してください'
            : q.valid
              ? '検索中…（原稿全体）'
              : '正規表現を確認してください';
        if (!q.search || !q.valid) return false;
        await new Promise((r) => setTimeout(r, 0));
        const start = performance.now(),
            cursor = q.getCursor(doc);
        let batch = performance.now();
        for (let next = cursor.next(); !next.done; next = cursor.next()) {
            if (current !== revision) return false;
            results.push(next.value);
            if (performance.now() - batch > 8) {
                report.textContent = `検索中… ${results.length.toLocaleString()}件`;
                await new Promise((r) => setTimeout(r, 0));
                batch = performance.now();
            }
        }
        if (current !== revision || view.state.doc !== doc) return false;
        matchedDoc = doc;
        key = k;
        report.textContent = results.length
            ? `${results.length.toLocaleString()}件（原稿全体・${((performance.now() - start) / 1000).toFixed(2)}秒）`
            : '見つかりません（原稿全体を検索済み）';
        return true;
    }
    function update() {
        revision++;
        clearTimeout(timer);
        matchedDoc = null;
        report.textContent = '検索を準備しています…';
        timer = setTimeout(() => {
            ready = scan();
        }, 100);
    }
    async function move(backward = false) {
        clearTimeout(timer);
        ready = scan();
        if (!(await ready) || !results.length) return;
        const s = view.state.selection.main;
        const hit = backward
            ? [...results].reverse().find((m) => m.to <= s.from) || results.at(-1)!
            : results.find((m) => m.from >= s.to && !(m.from === s.from && m.to === s.to)) ||
              results[0];
        view.dispatch({
            selection: { anchor: hit.from, head: hit.to },
            effects: EditorView.scrollIntoView(hit.from, { y: 'center' }),
            userEvent: 'select.search',
        });
        report.textContent = `${results.indexOf(hit) + 1} / ${results.length.toLocaleString()}件（原稿全体）`;
    }
    host.addEventListener('input', () => {
        view.dispatch({ effects: setSearchQuery.of(query()) });
        update();
    });
    host.addEventListener('change', update);
    host.addEventListener(
        'click',
        (e) => {
            const b = (e.target as Element).closest('button');
            if (b?.name === 'next' || b?.name === 'prev') {
                e.preventDefault();
                e.stopImmediatePropagation();
                move(b.name === 'prev');
            } else if (b) {
                view.dispatch({ effects: setSearchQuery.of(query()) });
            }
        },
        true,
    );
    // パネル内部の既定キー処理にも渡さず、IMEの既定動作は妨げない。
    host.addEventListener(
        'keydown',
        (e) => {
            if (e.isComposing || e.keyCode === 229) {
                e.stopImmediatePropagation();
                return;
            }
            if (e.key === 'Enter' && (e.target as HTMLInputElement).name === 'search') {
                e.preventDefault();
                e.stopImmediatePropagation();
                move(e.shiftKey);
            }
        },
        true,
    );
    return { update, move };
}
