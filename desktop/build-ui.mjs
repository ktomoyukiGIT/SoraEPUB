import * as esbuild from 'esbuild';
import {cpSync,readFileSync,writeFileSync,mkdirSync} from 'node:fs';
const out='../target/desktop-ui';mkdirSync(out,{recursive:true});
await esbuild.build({entryPoints:['app/src/main.ts'],bundle:true,format:'esm',target:['safari16','chrome109','firefox115'],outfile:out+'/app.js',legalComments:'inline'});
cpSync('app/static',out,{recursive:true});const version=JSON.parse(readFileSync('package.json','utf8')).version;
writeFileSync(out+'/index.html',readFileSync(out+'/index.html','utf8').replace('__SORAEPUB_VERSION__',version));

cpSync('../THIRD_PARTY_NOTICES.txt',out+'/THIRD_PARTY_NOTICES.txt');
