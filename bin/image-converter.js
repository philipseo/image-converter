#!/usr/bin/env node
'use strict';

const { spawnSync } = require('node:child_process');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');

const SUPPORTED = ['darwin-arm64', 'darwin-x64', 'linux-arm64', 'linux-x64', 'win32-x64'];

const platform = `${process.platform}-${process.arch}`;
const file = process.platform === 'win32' ? 'image-converter.exe' : 'image-converter';
const binary = path.join(__dirname, platform, file);

if (!fs.existsSync(binary)) {
  console.error(`image-converter: ${platform} is not supported. Supported: ${SUPPORTED.join(', ')}`);
  process.exit(1);
}

const result = spawnSync(binary, process.argv.slice(2), { stdio: 'inherit' });
if (result.error) {
  console.error(`image-converter: ${result.error.message}`);
  process.exit(1);
}
if (result.signal) {
  process.exit(128 + (os.constants.signals[result.signal] ?? 0));
}
// `status`가 null이면 `process.exit(null)`이 0으로 끝난다
process.exit(result.status ?? 1);
