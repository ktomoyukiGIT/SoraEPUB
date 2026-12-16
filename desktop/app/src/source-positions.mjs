// UTF-8の診断位置から行番号を求める。原稿の符号化と走査は一回だけ行う。
export function diagnosticLines(source, diagnostics) {
    const bytes = new TextEncoder().encode(source), starts = [0];
    for (let i = 0; i < bytes.length; i++) if (bytes[i] === 10) starts.push(i + 1);
    return diagnostics.map(({ byte_offset }) => {
        let low = 0, high = starts.length;
        while (low + 1 < high) {
            const mid = (low + high) >>> 1;
            if (starts[mid] <= byte_offset) low = mid;
            else high = mid;
        }
        return low + 1;
    });
}
export function manuscriptPageStarts(source) {
    return [1, ...source.split('\n').flatMap((line, i) =>
        /^(?:［＃改ページ］|［＃改丁］|［＃改見開き］)$/.test(line.replace(/\r$/, '')) || line.includes('\f') ? [i + 2] : [])];
}
