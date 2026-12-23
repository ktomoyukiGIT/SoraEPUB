import { accessibilityPane, isAccessibilityEmpty } from '../../../ui/accessibility.mjs';
import { colophonPane } from './colophon-pane';
import { coverPicker, type CoverImages } from './cover-picker';
export function requestMetadata(
    book: any,
    paths: string[],
    images: CoverImages,
    previewColophon: (input: any) => Promise<string>,
    startTab = '基本',
): Promise<any | null> {
    return new Promise((resolve) => {
        const d = document.createElement('dialog');
        d.className = 'dlg metadata-dialog';
        d.id = 'metadata-dialog';
        const form = document.createElement('form'),
            h = document.createElement('h2');
        h.textContent = '書誌';
        form.append(h);
        const tabs = document.createElement('div');
        tabs.className = 'metadata-tabs';
        tabs.setAttribute('role', 'tablist');
        const panes: HTMLElement[] = [];
        const controls = new Map<string, HTMLInputElement | HTMLTextAreaElement>();
        for (const name of ['基本', '作者', '詳細', '奥付', 'アクセシビリティ']) {
            const pane = document.createElement('section');
            pane.hidden = panes.length > 0;
            panes.push(pane);
            const b = document.createElement('button');
            b.type = 'button';
            b.textContent = name;
            b.setAttribute('role', 'tab');
            b.setAttribute('aria-selected', String(panes.length === 1));
            b.onclick = () => {
                panes.forEach((p) => (p.hidden = p !== pane));
                [...tabs.children].forEach((t) => t.setAttribute('aria-selected', String(t === b)));
            };
            tabs.append(b);
        }
        const content = document.createElement('div');
        content.className = 'metadata-panes';
        content.append(...panes);
        form.append(tabs, content);
        const m = book.metadata || {};
        let save: HTMLButtonElement = document.createElement('button');
        function field(
            pane: HTMLElement,
            key: string,
            label: string,
            value: any,
            multiline = false,
        ) {
            const l = document.createElement('label');
            l.className = 'field';
            const title = document.createElement('span');
            title.textContent = label;
            const c = multiline
                ? document.createElement('textarea')
                : document.createElement('input');
            c.name = key;
            c.setAttribute('aria-label', label);
            c.value = Array.isArray(value) ? value.join('\n') : value || '';
            if (c instanceof HTMLTextAreaElement) c.rows = 3;
            l.append(title, c);
            pane.append(l);
            controls.set(key, c);
            return c;
        }
        panes[0].className = 'metadata-basic';
        const basic = document.createElement('div');
        basic.className = 'metadata-fields';
        const cover = coverPicker(book.cover_path || '', paths, images, (busy) => {
            save.disabled = busy;
        });
        panes[0].append(cover.host, basic);
        controls.set('cover_path', cover.path);
        field(basic, 'title', '書名', book.title).parentElement!.classList.add('wide');
        field(basic, 'title_reading', '書名の読み', book.title_reading);
        field(basic, 'subtitle', '副題', m.subtitle);
        field(basic, 'publisher', '出版者', book.publisher);
        const date = field(basic, 'date', '発行日', book.date) as HTMLInputElement;
        date.type = 'date';
        date.parentElement!.classList.add('date-field');
        const today = document.createElement('button');
        today.type = 'button';
        today.textContent = '今日';
        today.onclick = () => {
            const now = new Date();
            date.value = `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, '0')}-${String(now.getDate()).padStart(2, '0')}`;
        };
        date.parentElement!.append(today);
        field(basic, 'series', 'シリーズ名', m.series);
        field(basic, 'series_position', '巻順（例：1、2.1）', m.series_position);
        field(basic, 'description', '説明', book.description, true).parentElement!.classList.add(
            'wide',
        );
        const other = document.createElement('details');
        other.className = 'metadata-other wide';
        const more = document.createElement('summary');
        more.textContent = '言語・識別子';
        other.append(more);
        basic.append(other);
        field(
            other,
            'languages',
            '言語（複数は改行、日本語はja）',
            m.languages?.length ? m.languages : ['ja'],
            true,
        );
        const id = field(
            other,
            'identifier',
            '識別子（同じ本では通常変更しません）',
            book.identifier,
        );
        const gen = document.createElement('button');
        gen.type = 'button';
        gen.textContent = '新しく作る';
        gen.onclick = () => (id.value = `urn:uuid:${crypto.randomUUID()}`);
        id.parentElement!.append(gen);
        const hint = document.createElement('p');
        hint.className = 'note';
        hint.textContent =
            '上から順に登録します。訳者・編者なども追加できます。「協力者」は補助的な参加者として登録します。';
        panes[1].append(hint);
        const people = document.createElement('div');
        people.id = 'metadata-people';
        panes[1].append(people);
        const rows: any[] = [];
        function addPerson(person: any = {}) {
            const row = document.createElement('div');
            row.className = 'metadata-person';
            const name = document.createElement('input'),
                reading = document.createElement('input'),
                role = document.createElement('select'),
                contributor = document.createElement('input');
            name.value = person.name || '';
            name.placeholder = '名前';
            name.setAttribute('aria-label', '作者の名前');
            reading.value = person.reading || '';
            reading.placeholder = '読み';
            reading.setAttribute('aria-label', '作者の読み');
            for (const [value, label] of [
                ['aut', '著'],
                ['trl', '訳'],
                ['edt', '編'],
                ['ill', '絵'],
                ['pht', '写真'],
                ['ctb', 'その他'],
            ])
                role.add(new Option(label, value));
            role.value = person.role || 'aut';
            role.setAttribute('aria-label', '役割');
            contributor.type = 'checkbox';
            contributor.checked = person.contributor || false;
            const cl = document.createElement('label');
            cl.className = 'person-contributor';
            cl.append(contributor, '協力者');
            const remove = document.createElement('button');
            remove.type = 'button';
            remove.textContent = '消す';
            const up = document.createElement('button');
            up.type = 'button';
            up.textContent = '↑';
            up.setAttribute('aria-label', '作者を上へ');
            const r = { row, name, reading, role, contributor };
            remove.onclick = () => {
                row.remove();
                rows.splice(rows.indexOf(r), 1);
            };
            up.onclick = () => {
                const i = rows.indexOf(r);
                if (i > 0) {
                    people.insertBefore(row, rows[i - 1].row);
                    [rows[i - 1], rows[i]] = [rows[i], rows[i - 1]];
                }
            };
            row.append(name, role, reading, cl, up, remove);
            rows.push(r);
            people.append(row);
        }
        const initial = m.people?.length
            ? m.people
            : book.creator
              ? [{ name: book.creator, reading: book.creator_reading, role: 'aut' }]
              : [{}];
        initial.forEach(addPerson);
        const add = document.createElement('button');
        add.type = 'button';
        add.textContent = '＋ 作者を足す';
        add.id = 'add-person';
        add.onclick = () => {
            addPerson();
            rows.at(-1).name.focus();
        };
        panes[1].append(add);
        for (const [key, label, multi] of [
            ['subjects', '分類・キーワード（1行に1件）', true],
            ['rights', '権利表示', true],
            ['source', '底本・出典', true],
            ['relations', '関連書籍・URL（1行に1件）', true],
            ['identifiers', '追加識別子・ISBN（1行に1件）', true],
            ['alternate_titles', '別題（1行に1件）', true],
            ['coverage', '対象地域・時代', false],
            ['work_type', '内容の種類（例：Text）', false],
        ] as const)
            field(panes[2], key, label, m[key], multi);
        const error = document.createElement('p');
        error.className = 'annotation-error';
        error.setAttribute('role', 'alert');
        const footer = document.createElement('footer');
        footer.className = 'metadata-footer';
        footer.append(error);
        form.append(footer);
        const buttons = document.createElement('div');
        buttons.className = 'buttons';
        const cancel = document.createElement('button');
        cancel.type = 'button';
        cancel.textContent = '戻る';
        save.type = 'submit';
        save.textContent = '決定';
        save.className = 'primary';
        buttons.append(cancel, save);
        footer.append(buttons);
        const finish = (value: any) => {
            colophon.dispose();
            cover.dispose();
            d.close();
            d.remove();
            resolve(value);
        };
        cancel.onclick = () => finish(null);
        d.oncancel = (e) => {
            e.preventDefault();
            finish(null);
        };
        form.oninput = form.onchange = () => {
            error.textContent = '';
            colophon.update();
        };
        const accessibility = accessibilityPane(m.accessibility);
        panes[4].append(accessibility.host);
        const draft = () => {
            const v = (key: string) => controls.get(key)!.value.trim(),
                lines = (key: string) =>
                    v(key)
                        .split(/\r?\n/)
                        .map((s) => s.trim())
                        .filter(Boolean);
            const persons = rows.map((r) => ({
                name: r.name.value.trim(),
                reading: r.reading.value.trim(),
                role: r.role.value,
                contributor: r.contributor.checked,
            }));
            if (persons.some((p) => !p.name && p.reading))
                throw Error('読みを指定した作者の名前を入力してください');
            const metadata = {
                ...m,
                accessibility: accessibility.value(),
                colophon: colophon.value(),
                people: persons.filter((p) => p.name),
                languages: lines('languages'),
                subjects: lines('subjects'),
                rights: v('rights'),
                source: v('source'),
                relations: lines('relations'),
                identifiers: lines('identifiers'),
                series: v('series'),
                series_position: v('series_position'),
                subtitle: v('subtitle'),
                alternate_titles: lines('alternate_titles'),
                coverage: v('coverage'),
                work_type: v('work_type'),
            };
            if (isAccessibilityEmpty(metadata.accessibility)) delete metadata.accessibility;
            if (
                !metadata.languages.length ||
                metadata.languages.some(
                    (l) => !/^[A-Za-z][A-Za-z0-9]{0,7}(?:-[A-Za-z0-9]{1,8})*$/.test(l),
                )
            )
                throw Error('言語はja、en、zh-Hantなどで指定してください');
            if (
                metadata.series_position &&
                (!metadata.series || !/^\d+(?:\.\d+)*$/.test(metadata.series_position))
            )
                throw Error('巻順はシリーズ名と数字で指定してください');
            const primary =
                metadata.people.find((p) => !p.contributor && p.role === 'aut') ||
                metadata.people.find((p) => !p.contributor) ||
                metadata.people[0];
            return {
                ...book,
                metadata,
                title: v('title'),
                title_reading: v('title_reading'),
                publisher: v('publisher'),
                date: v('date'),
                description: v('description'),
                identifier: v('identifier'),
                cover_path: v('cover_path') || null,
                creator: primary?.name || '',
                creator_reading: primary?.reading || '',
            };
        };
        const colophon = colophonPane(m.colophon, draft, previewColophon);
        panes[3].append(colophon.host);
        form.onsubmit = (e) => {
            e.preventDefault();
            try {
                cover.validate();
                const result = draft();
                if (result.metadata.colophon.enabled && !result.metadata.colophon.heading)
                    throw Error('奥付の見出しを入力してください');
                finish(result);
            } catch (e) {
                error.textContent = (e as Error).message;
            }
        };
        d.append(form);
        document.body.append(d);
        d.showModal();
        if (startTab !== '基本') {
            const i = ['基本', '作者', '詳細', '奥付', 'アクセシビリティ'].indexOf(startTab);
            if (i >= 0) (tabs.children[i] as HTMLButtonElement).click();
        }
        if (startTab === '基本') controls.get('title')!.focus();
        h.style.cursor = 'move';
        h.onpointerdown = (e) => {
            const r = d.getBoundingClientRect(),
                x = e.clientX,
                y = e.clientY;
            d.style.margin = '0';
            d.style.left = r.left + 'px';
            d.style.top = r.top + 'px';
            h.setPointerCapture(e.pointerId);
            h.onpointermove = (m) => {
                d.style.left =
                    Math.max(0, Math.min(innerWidth - d.offsetWidth, r.left + m.clientX - x)) +
                    'px';
                d.style.top =
                    Math.max(0, Math.min(innerHeight - d.offsetHeight, r.top + m.clientY - y)) +
                    'px';
            };
            h.onpointerup = () => (h.onpointermove = null);
        };
    });
}
