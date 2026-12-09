import { defineConfig } from 'vite';
export default defineConfig({ publicDir:false, define:{__APP_VERSION__:'"1.1.0"'}, resolve:{alias:{'@capacitor/core':'./src/server-core/capacitor-shim.ts'}}, worker:{format:'es'},
 build:{ lib:{entry:'src/connect-tools.ts',formats:['es'],fileName:()=>'restock-tools.js'}, outDir:'/tmp/ctout', emptyOutDir:true, minify:true, rolldownOptions:{output:{codeSplitting:false}} } });
