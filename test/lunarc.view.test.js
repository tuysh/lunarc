import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import fs from "node:fs";
import test from "node:test";
import { Script } from "node:vm";

import { sandbox } from "./lunarc.fixture.js";

function triangle(edit = () => {}, length = 56) {
	const data = Buffer.alloc(length);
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

test("aligned comparisons share a camera without revealing parent folder names", t=>{
	const {ok, cli, write, read, file}=sandbox(t);
	write("privado1/Mapa.glb", triangle());
	write("privado2/Mapa.glb", triangle());
	const args=["model","view","--aligned","privado1/Mapa.glb","--json","-o","Puente.html"];
	assert.equal(cli(args).status,1);
	assert.equal(fs.existsSync(file("Puente.html")),false);
	const result=JSON.parse(ok([...args,"privado2/Mapa.glb"]));
	assert.equal(result.aligned,true);
	assert.deepEqual(result.models.map(m=>m.name),["1 · Mapa","2 · Mapa"]);
	const viewer=read("Puente.html");
	assert.doesNotMatch(viewer,/privado1|privado2/);
	assert.match(viewer,/"aligned":true/);
	assert.match(viewer,/Encuadre común/);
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

const png = Buffer.from("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=", "base64");

function painted(edit = () => {}, extra = 0) {
	return triangle((doc, data) => {
		doc.buffers[0].byteLength = data.length;
		doc.bufferViews.push({buffer:0,byteOffset:56,byteLength:36},{buffer:0,byteOffset:92,byteLength:12},
			{buffer:0,byteOffset:104,byteLength:png.length});
		doc.accessors.push({bufferView:2,type:"VEC3",count:3,componentType:5126},
			{bufferView:3,type:"VEC2",count:3,componentType:5123,normalized:true});
		for (let i=0;i<3;i++) {
			data.writeFloatLE(Math.SQRT1_2,56+12*i);
			data.writeFloatLE(Math.SQRT1_2,60+12*i);
		}
		data.writeUInt16LE(65535,96);
		data.writeUInt16LE(32768,102);
		png.copy(data,104);
		doc.images=[{bufferView:4,mimeType:"image/png"}];
		doc.textures=[{source:0,sampler:0}];
		doc.samplers=[{wrapS:33071,magFilter:9728}];
		doc.nodes[1].scale=[-2,1,1];
		const primitive=doc.meshes[0].primitives[0];
		Object.assign(primitive.attributes,{NORMAL:2,TEXCOORD_0:3});
		doc.materials=[{alphaMode:"MASK",alphaCutoff:0.33,pbrMetallicRoughness:{
			baseColorTexture:{index:0}, metallicRoughnessTexture:{index:0},metallicFactor:0.25,roughnessFactor:0.67},
			normalTexture:{index:0,scale:0.6},emissiveTexture:{index:0},emissiveFactor:[0.25,0.5,0.75],
			extensions:{KHR_materials_emissive_strength:{emissiveStrength:2}}}];
		doc.meshes[0].primitives.push(primitive);
		edit(doc,data);
	},104 + Math.ceil(png.length/4)*4 + extra);
}

test("portable materials reuse GLB images, transform normals, retain UVs and expose independent PBR channels",t=>{
	const {write,read,ok}=sandbox(t);
	write("prueba.glb",painted());
	const report=JSON.parse(ok(["model","view","prueba.glb","--json","-o","materiales.html"]));
	assert.equal(report.models[0].textures,1);
	const page=read("materiales.html");
	const [model]=JSON.parse(page.match(/id="data">([\s\S]*?)<\/script>/)[1]);
	assert.equal(model.images.length,1);
	assert.deepEqual(Buffer.from(model.images[0].data,"base64"),png);
	assert.deepEqual(model.images[0].wrap,[33071,10497]);
	assert.deepEqual(model.images[0].filter,[9987,9728]);
	const surface=model.parts[0].surfaces[0];
	assert.deepEqual(surface.color,[1,1,1,1]);
	assert.equal(surface.tangents,undefined);
	assert.deepEqual(surface.coordinates.slice(0,2),[[0,0],[1,0]]);
	assert.ok(Math.abs(surface.coordinates[2][1]-32768/65535)<1e-6);
	assert.ok(Math.abs(surface.normals[0][0]+1/Math.sqrt(5))<1e-6);
	assert.ok(Math.abs(surface.normals[0][1]-2/Math.sqrt(5))<1e-6);
	assert.equal(surface.textured,true);
	assert.deepEqual(surface.material,{base:0,normal:0,packed:0,emission:0,alpha:"MASK",cutoff:0.33,
		roughness:0.67,metalness:0.25,normalScale:0.6,emissive:[0.5,1,1.5]});
	assert.match(page,/Materiales para Studio/);
	assert.match(page,/RoughnessMap/);
	assert.match(page,/MetalnessMap/);
});

test("portable normal maps keep tangent direction and handedness through a mirrored non-uniform scale",t=>{
	const {write,read,ok,file,cli}=sandbox(t);
	const sample=(edit=()=>{})=>painted((doc,bytes)=>{
		const start=bytes.length-48;
		doc.bufferViews.push({buffer:0,byteOffset:start,byteLength:48});
		doc.accessors.push({bufferView:5,type:"VEC4",count:3,componentType:5126});
		doc.meshes[0].primitives[0].attributes.TANGENT=4;
		for(let i=0;i<3;i++){
			bytes.writeFloatLE(Math.SQRT1_2,start+16*i);
			bytes.writeFloatLE(-Math.SQRT1_2,start+16*i+4);
			bytes.writeFloatLE(i===2?-1:1,start+16*i+12);
		}
		edit(doc,bytes,start);
	},48);
	write("ok.glb",sample());
	ok(["model","view","ok.glb","-o","basis.html"]);
	const [model]=JSON.parse(read("basis.html").match(/id="data">([\s\S]*?)<\/script>/)[1]);
	const {tangents,normals}=model.parts[0].surfaces[0];
	assert.deepEqual(tangents.map(v=>v[3]),[-1,-1,1]);
	const [x,y,z]=tangents[0];
	assert.ok(Math.abs(x+2/Math.sqrt(5))<1e-6 && Math.abs(y+1/Math.sqrt(5))<1e-6 && z===0);
	assert.ok(Math.abs(normals[0][0]*x+normals[0][1]*y)<1e-6);
	for(const edit of [
		doc=>{doc.accessors[4].count=2;},
		doc=>{doc.accessors[4].type="VEC3";},
		(_,b,start)=>b.writeFloatLE(0,start+12),
		(_,b,start)=>b.writeFloatLE(NaN,start),
		(_,b,start)=>b.fill(0,start,start+12),
	]){
		write("bad.glb",sample(edit));
		assert.equal(cli(["model","view","bad.glb","-o","bad.html"]).status,1);
		assert.ok(!fs.existsSync(file("bad.html")));
	}
});

test("bad UVs, invalid channels and unsupported texture references cannot leak into the portable viewer",t=>{
	const {write,file,cli}=sandbox(t);
	for (const edit of [
		d=>{d.images[0].uri="https://example.invalid/c.png";},
		d=>{d.images[0].mimeType="image/jpeg";},
		d=>{d.images[0].bufferView=99;},
		d=>{d.textures[0].source=1;},
		d=>{d.textures[0].sampler=20;},
		d=>{d.samplers[0].magFilter=999;},
		d=>{d.accessors[3].normalized=false;},
		d=>{d.accessors[2].count=1;},
		d=>{delete d.meshes[0].primitives[0].attributes.TEXCOORD_0;},
		d=>{d.materials[0].normalTexture.texCoord=2;},
		d=>{d.materials[0].pbrMetallicRoughness.baseColorTexture.extensions={KHR_texture_transform:{offset:[0,1]}};},
		d=>{d.materials[0].pbrMetallicRoughness.metallicFactor=-1;},
		d=>{d.materials[0].alphaMode="none";},
		(_d,bin)=>{bin.writeFloatLE(NaN,56);},
		(_d,bin)=>{bin.writeUInt32BE(4097,104+16);},
	]) {
		write("invalid.glb",painted(edit));
		const result=cli(["model","view","invalid.glb","-o","view.html","--json"]);
		assert.equal(result.status,1,String(edit));
		assert.equal(JSON.parse(result.stdout).ok,false);
		assert.ok(!fs.existsSync(file("view.html")));
	}
});
