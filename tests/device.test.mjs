import test from 'node:test'
import assert from 'node:assert/strict'
import {supported} from '../src/device.js'
const band={screenWidth:212,screenHeight:520,product:'miwear.watch.q66cn',osVersionName:'4.100.211'}
test('4.100.211 and placeholder releases',()=>{
  for(const osVersionName of ['4.100.211','user-4.100.211-cn','0.0.0','0.0.0.0','',undefined])
    assert.equal(supported({...band,osVersionName}),true,osVersionName)
  assert.equal(supported({model:'Xiaomi Smart Band 11',osVersionName:'0.0.0'}),true)
  assert.equal(supported({screenWidth:'212',screenHeight:'520',osVersionName:'0.0.0'}),true)
})
test('incompatible firmware or known other models cannot pass the fallback',()=>{
  for(const osVersionName of ['4.100.179','4.100.2111','14.100.211','4.100.211.1','3.1.33'])
    assert.equal(supported({...band,osVersionName}),false)
  for(const patch of [{product:'miwear.watch.o66cn'},{model:'Xiaomi Smart Band 10'},{model:'小米手环 10 Pro'},{screenHeight:480},{screenWidth:336},{product:'Q66NFC'}])
    assert.equal(supported({...band,osVersionName:'0.0.0',...patch}),false)
  assert.equal(supported({}),false)
})
