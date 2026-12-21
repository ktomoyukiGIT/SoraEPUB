"""製品ソースを変更せず、診断時計付きの専用バンドルと背景用空ウインドウを作る。"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import plistlib
import shutil
import subprocess

ROOT=Path(__file__).resolve().parents[2]
if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('output',type=Path);args=parser.parse_args()
    out=args.output.resolve();out.mkdir(parents=True,exist_ok=False)
    stage=out/'source';(stage/'desktop').mkdir(parents=True)
    shutil.copytree(ROOT/'crates',stage/'crates');shutil.copy2(ROOT/'Cargo.toml',stage/'Cargo.toml');shutil.copy2(ROOT/'Cargo.lock',stage/'Cargo.lock')
    shutil.copytree(ROOT/'desktop/src-tauri',stage/'desktop/src-tauri',ignore=shutil.ignore_patterns('target'))
    (stage/'desktop/app/src').mkdir(parents=True);shutil.copy2(ROOT/'desktop/app/src/palette.json',stage/'desktop/app/src/palette.json')
    src=stage/'desktop/src-tauri/src';shutil.copy2(ROOT/'tools/performance/native_pulse.rs',src/'performance_pulse.rs')
    main=src/'main.rs';text=main.read_text();main.write_text(text.replace('mod files;','mod performance_pulse;\nmod files;',1))
    smoke=src/'smoke.rs';text=smoke.read_text();needle='        // 保存ダイアログを含む専用試験。通常起動には適用しない。';assert text.count(needle)==1;smoke.write_text(text.replace(needle,'        crate::performance_pulse::start();\n'+needle))
    ui=out/'ui';shutil.copytree(ROOT/'target/desktop-ui',ui);shutil.copy2(ROOT/'tools/performance/native.mjs',ui/'desktop-smoke.mjs')
    script=ui/'app.js';text=script.read_text();assert 'window.__TAURI__.core.invoke' in text
    script.write_text(text.replace('window.__TAURI__.core.invoke','(window.__nativePerfInvoke || window.__TAURI__.core.invoke)'))
    env=dict(os.environ,CARGO_HOME=os.environ.get('CARGO_HOME','/tmp/soraepub-cargo'),CARGO_TARGET_DIR=str(ROOT/'target/desktop'),TAURI_CONFIG=json.dumps({'build':{'frontendDist':str(ui)}}))
    subprocess.run(['cargo','build','--manifest-path',str(stage/'desktop/src-tauri/Cargo.toml'),'--features','tauri/custom-protocol','--release','--offline','--locked'],env=env,check=True)
    bundle=out/'SoraEPUB.app';shutil.copytree(ROOT/'target/desktop/release/bundle/macos/SoraEPUB.app',bundle);binary=bundle/'Contents/MacOS/soraepub-desktop';shutil.copy2(ROOT/'target/desktop/release/soraepub-desktop',binary)
    subprocess.run(['codesign','--force','--deep','--sign','-',str(bundle)],check=True)
    cover=out/'NativeCover.app';(cover/'Contents/MacOS').mkdir(parents=True)
    with (cover/'Contents/Info.plist').open('wb') as f:plistlib.dump({'CFBundleIdentifier':'org.soraepub.performance-cover','CFBundleName':'NativeCover','CFBundleExecutable':'native-cover','CFBundlePackageType':'APPL','NSPrincipalClass':'NSApplication'},f)
    subprocess.run(['swiftc','-module-cache-path',str(out/'swift-cache'),str(ROOT/'tools/performance/cover.swift'),'-o',str(cover/'Contents/MacOS/native-cover')],check=True)
    subprocess.run(['codesign','--force','--deep','--sign','-',str(cover)],check=True)
    (out/'build.json').write_text(json.dumps({'bundle':str(bundle),'binary_sha256':hashlib.sha256(binary.read_bytes()).hexdigest(),'native_script_sha256':hashlib.sha256((ui/'desktop-smoke.mjs').read_bytes()).hexdigest(),'instrumented_source_copy':str(stage)},indent=2)+'\n')
    print(bundle)
