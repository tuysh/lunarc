import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import fs from "node:fs";
import test from "node:test";
import { Script } from "node:vm";

import { sandbox } from "./lunarc.fixture.js";

function triangle(edit = () => {}) {
	const data = Buffer.alloc(56);
	for (const [i, vertex] of [[0,[0,0,0]], [1,[1,0,0]], [2,[0,1,0]]]) {
		for (let axis = 0; axis < 3; axis++) data.writeFloatLE(vertex[axis], 16*i + 4*axis);
		data.writeUInt16LE(i,48+2*i);
	}
	const document = {
		asset: {version: "2.0"}, scene:0, scenes:[{nodes:[0]}],
		nodes: [{translation:[2,-1,3], children:[1]}, {mesh:0, scale:[2,1,1], name:"<pieza>&</script>"}],
		meshes: [{primitives: [{attributes:{POSITION:0},indices:1,material:0}]}],
		materials: [{pbrMetallicRoughness: {baseColorFactor:[1,0,0,1]}}],
		buffers:[{byteLength:56}],
		bufferViews: [{buffer:0,byteLength:48,byteStride:16},{buffer:0,byteLength:6,byteOffset:48}],
		accessors: [
			{bufferView:0,componentType:5126,type:"VEC3",count:3},
			{bufferView:1,componentType:5123,type:"SCALAR",count:3},
		],
	};
	edit(document,data);
	const text = Buffer.from(JSON.stringify(document));
	const padded = Math.ceil(text.length / 4) * 4;
	const buffer = Buffer.alloc(28 + padded + data.length, 32);
	buffer.write("glTF",0);buffer.writeUInt32LE(2,4);buffer.writeUInt32LE(buffer.length,8);
	buffer.writeUInt32LE(padded,12);buffer.write("JSON",16);text.copy(buffer,20);
	buffer.writeUInt32LE(data.length,20+padded);buffer.write("BIN\0",24+padded);data.copy(buffer,28+padded);
	return buffer;
}

test("an offline viewer preserves transforms, escapes untrusted names and requires no Blender or network", (t)=>{
	const { file,ok,cli,write,read } = sandbox(t);
	const env = { LUNARC_BLENDER:file("missing") };
	write("piezas/niño & <objeto>.glb",triangle());
	write("otro.glb",triangle(doc=>{
		doc.nodes[0].matrix=[1,0,0,0,0,1,0,0,0,0,1,0,8,7,6,1];
		doc.nodes[1].rotation=[0,0,1,0];delete doc.meshes[0].primitives[0].indices;
	}));
	const args=["model","view","piezas/niño & <objeto>.glb","otro.glb","--json","-o","revisión.html"];
	const output=JSON.parse(ok(args,{env}));
	assert.ok(output.ok);
	assert.deepEqual(output.models.map(m=>m.triangles),[1,1]);
	const html=read("revisión.html");
	assert.equal(Buffer.byteLength(html),output.bytes);
	assert.ok(!html.includes(file("piezas")));
	assert.doesNotMatch(html, /<pieza>|<objeto>|<script src|https?:\/\//);
	assert.match(html,/default-src 'none'/);
	const source=html.match(/<script>([\s\S]*?)<\/script>/)[1];
	const digest = createHash("sha256").update(source).digest("base64");
	assert.ok(html.includes("script-src 'sha256-"+digest+"'"));
	new Script(source);
	const catalog = JSON.parse(html.match(/id="data">([\s\S]*?)<\/script>/)[1]);
	assert.equal(catalog[0].parts[0].name,"<pieza>&</script>");
	const surface = catalog[0].parts[0].surfaces[0];
	assert.deepEqual(surface.positions,[[2,-1,3],[4,-1,3],[2,0,3]]);
	assert.deepEqual(surface.indices,[0,1,2]);
	assert.deepEqual(surface.color,[1,0,0,1]);
	assert.equal(surface.uv,false);
	assert.deepEqual(catalog[1].parts[0].surfaces[0].positions,[[8,7,6],[6,7,6],[8,6,6]]);
	assert.notEqual(cli(args,{env}).status,0);
	assert.equal(read("revisión.html"),html);
});

test("viewer rejects malformed, cyclic and unsupported GLBs without creating partial HTML",t=>{
	const {file,write,cli}=sandbox(t);
	write("ok.glb",triangle());
	for(const edit of [
		d=>{d.nodes[1].children=[0];},
		d=>{d.nodes[1].mesh=1234;},
		d=>{d.accessors[0].byteOffset=10000;},
		d=>{d.buffers[0].uri="file:///personal";},
		d=>{d.skins=[{}];},
		d=>{d.meshes[0].primitives[0].mode=1;},
		d=>{d.bufferViews[0].byteStride=0;},
		d=>{d.accessors[1].count=2;},
		(d,bin)=>{bin.writeUInt16LE(5,48);},
		(d,bin)=>{bin.writeFloatLE(NaN,8);},
	]) {
		write("mal.glb",triangle(edit));
		const result=cli(["model","view","ok.glb","mal.glb","-o","out.html","--json"]);
		assert.equal(result.status,1,result.stderr);
		assert.ok(!JSON.parse(result.stdout).ok);
		assert.ok(!fs.existsSync(file("out.html")));
	}
	for (const data of [Buffer.alloc(0),triangle().subarray(0,20),Buffer.from("glTF")]) {
		write("mal.glb",data);
		assert.equal(cli(["model","view","mal.glb","-o","out.html"]).status,1);
		assert.ok(!fs.existsSync(file("out.html")));
	}
});
