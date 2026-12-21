/* 3DEP displays for the storm study. All offsets are relative to an individual reported point.
   A 2D view uses the same terrain samples, mask and snapped probe when WebGL is unavailable. */
const StormScene = (() => {
  "use strict";
  const {el,fmt}=Atlas, n=Storm.size, step=Storm.spacing, center=(n-1)/2, radius=center*step;
  const clamp=(v,lo,hi)=>Math.min(hi,Math.max(lo,v));
  const square=(x,z)=>clamp(Math.round(x),0,n-1)+clamp(Math.round(z),0,n-1)*n;
  const east=i=>step*(i%n-center), south=i=>step*(Math.floor(i/n)-center);
  const mid=square(center,center);
  const interval=grid=>[1,2,5,10,20,50,100,200,500].find(v=>v*170>=grid.high_dm-grid.low_dm)||1000;
  function markers(record) {
    const [lon,lat]=record.point, rad=Math.PI/180;
    const a=6378137, f=1/298.257223563, e=f*(2-f), d=1-e*Math.sin(lat*rad)**2;
    const dx=a*Math.cos(lat*rad)*rad/Math.sqrt(d), dy=a*rad*(1-e)/d**1.5;
    const out=[];
    for (const p of record.markers||[]) {
      if (!p.point) continue;
      const x=(p.point[0]-lon)*dx,z=(lat-p.point[1])*dy;
      if (Math.abs(x)<=radius && Math.abs(z)<=radius) out.push({...p,x,z});
    }
    return out;
  }
  function ground(field,x,z) {
    const u=center+x/step,v=center+z/step,i=Math.floor(u),j=Math.floor(v),h=field.z;
    return ((1-v+j)*((1-u+i)*h[square(i,j)]+(u-i)*h[square(i+1,j)])+
      (v-j)*((1-u+i)*h[square(i,j+1)]+(u-i)*h[square(i+1,j+1)]))/10;
  }
  function path(field,probe) {
    const points=[probe];
    let length=0;
    while (field.below[points.at(-1)]!==-1) {
      const i=points.at(-1),j=field.below[i];
      if (field.z[j]>=field.z[i]) throw Error("Non-descending terrain path");
      length+=Math.hypot(east(i)-east(j),south(i)-south(j));
      points.push(j);
    }
    return {points,length};
  }
  function report(index,s,probe) {
    const {field,site,record}=s;
    const {points,length}=path(field,probe);
    const edge=points.at(-1);
    const end=Math.max(Math.abs(east(edge)),Math.abs(south(edge)))===radius ? "edge" : "interior stop";
    const role=["outside selected drainage","inside cell","uphill contributor"][site.mask[probe]];
    el("probe"+index).textContent="Probe · E "+east(probe)+" m, N "+(-south(probe))+" m · "+
      fmt(field.z[probe]/10,1)+" m · "+role+" · downhill "+fmt(length)+" m to "+end;
    const total=record.markers?.length||0, counted=markers(record).length;
    const withheld=Object.keys(record.withheld||{}).length;
    el("features"+index).textContent=record.source==="echo" ?
      counted+" of "+total+" feature rows inside · "+withheld+" water keys withheld" :
      "Program coordinate · no ECHO features assigned";
    el("range"+index).textContent=fmt(s.grid.low_dm/10,1)+" – "+fmt(s.grid.high_dm/10,1)+" m"+
      (el("map"+index).hidden||!el("contours").checked?"":" · "+fmt(interval(s.grid))+" m contours");
    return points;
  }
  function colors(s, mask) {
    const {grid,field,site}=s;
    const palette=[[39,97,86],[85,143,110],[158,183,117],[213,201,138],[246,227,188]];
    const pixels=new Uint8Array(n*n*4);
    for (let i=0;i<n*n;i++) {
      const f=clamp(4*(field.z[i]-grid.low_dm)/Math.max(1,grid.high_dm-grid.low_dm),0,3.99999);
      const k=Math.floor(f);
      let rgb=palette[k].map((x,j)=>Math.round(x+(palette[k+1][j]-x)*(f-k)));
      if (mask && site.mask[i]) rgb=site.mask[i]===1?[255,170,51]:[21,210,225];
      pixels.set([...rgb,255],4*i);
    }
    return pixels;
  }
  function sampleClick(canvas,callback) {
    let down=null;
    canvas.addEventListener("pointerdown",e=>{down=e.isPrimary?[e.clientX,e.clientY]:null;});
    canvas.addEventListener("pointercancel",()=>{down=null;});
    canvas.addEventListener("pointerup",e=>{
      if (!down||!e.isPrimary||Math.hypot(down[0]-e.clientX,down[1]-e.clientY)>6) return;
      const rect=canvas.getBoundingClientRect();
      callback((e.clientX-rect.left)/rect.width,(e.clientY-rect.top)/rect.height);
      down=null;
    });
  }
  function flat(index,pick) {
    const canvas=el("flat"+index), ctx=canvas.getContext("2d");
    canvas.width=canvas.height=975;
    sampleClick(canvas,(x,y)=>pick(square(x*n-.5,y*n-.5)));
    return function draw(s,probe,opts) {
      const points=report(index,s,probe), px=canvas.width/n;
      const raw=colors(s,opts.mask);
      for (let i=0;i<n*n;i++) {
        const [r,g,b]=raw.slice(i*4,i*4+3);
        ctx.fillStyle="rgb("+r+","+g+","+b+")";
        ctx.fillRect((i%n)*px,Math.floor(i/n)*px,px,px);
      }
      const ix=x=>(x/step+center+.5)*px;
      const dot=(x,y,size,color)=>{
        ctx.beginPath();ctx.arc(ix(x),ix(y),size,0,Math.PI*2);
        ctx.fillStyle=color;ctx.fill();ctx.lineWidth=4;ctx.strokeStyle="#093e33";ctx.stroke();
      };
      ctx.beginPath();
      for (const i of points) ctx.lineTo(ix(east(i)),ix(south(i)));
      ctx.lineWidth=6;ctx.strokeStyle="#832e52";ctx.stroke();
      if (opts.features) for (const m of markers(s.record)) dot(m.x,m.z,10,"#d8a4ff");
      dot(0,0,12,"#fff");
      dot(east(probe),south(probe),8,"#f66b7d");
    };
  }

  async function load(runtime) {
    const bytes=s=>Uint8Array.from(atob(s),c=>c.charCodeAt(0));
    const text=k=>new TextDecoder().decode(bytes(runtime[k]));
    el("license").textContent=text("LICENSE");
    const moduleUrl=code=>URL.createObjectURL(new Blob([code],{type:"text/javascript"}));
    const core=moduleUrl(text("three.core.js"));
    const three=moduleUrl(text("three.module.js").replaceAll("./three.core.js",core));
    const controls=moduleUrl(text("OrbitControls.js").replaceAll("'three'","'"+three+"'"));
    const engine=moduleUrl(text("f3d_runtime.js"));
    try {
      const [T,{OrbitControls},{initSync,F3dMarchingCubes}]=await Promise.all([import(three),import(controls),import(engine)]);
      initSync({module:bytes(runtime["f3d_runtime_bg.wasm"])});
      return {T,OrbitControls,F3dMarchingCubes};
    } finally {
      for (const url of [core,three,controls,engine]) URL.revokeObjectURL(url);
    }
  }

  function surface(s,engine) {
    const {T,F3dMarchingCubes}=engine;
    const {field,grid}=s;
    const dim=n+5,half=dim/2,low=grid.low_dm/10,range=(grid.high_dm-grid.low_dm)/10;
    const vertical=Math.max(.25,range/(dim-18)),base=low+range/2;
    const mc=new F3dMarchingCubes(dim,false,false,200000);
    let count,positions;
    try {
      mc.reset();
      mc.isolation=0;
      for (let z=0;z<dim;z++) for (let x=0;x<dim;x++) {
        const top=12+(field.z[square(x-3,z-3)]/10-low)/vertical;
        const edge=Math.min(x-2.5,dim-x-2.5,z-2.5,dim-z-2.5);
        for (let y=0;y<dim;y++) mc.setCell(x,y,z,Math.min(edge,y-2.5,top-y));
      }
      count=mc.update(false);
      if (mc.bufferOverflowed||count<6*(n-1)**2||count%3) throw Error("Incomplete FrankenThreeD terrain");
      positions=new Float32Array(count*3);
      mc.copyActivePositions(positions);
    } finally { mc.free(); }
    const uv=new Float32Array(count*2);
    const shade=new Float32Array(count*3);
    const ceiling=grid.high_dm/10;
    for (let i=0;i<count;i++) {
      const x=positions[i*3]*half,z=positions[i*3+2]*half,y=(positions[i*3+1]+1)*half;
      positions[i*3]=x*step;
      positions[i*3+1]=low-base+(y-12)*(y<11.999?4:vertical);
      positions[i*3+2]=z*step;
      const wall=y<11.99||Math.max(Math.abs(x),Math.abs(z))>center+.48;
      uv.set(wall?[.5/(n+1),.5/n]:[(x+center+1.5)/(n+1),(z+center+.5)/n],2*i);
      shade.set(wall?[.74,.85,.82]:[1,1,1],3*i);
    }
    const geometry=new T.BufferGeometry();
    geometry.setAttribute("position",new T.BufferAttribute(positions,3));
    geometry.setAttribute("uv",new T.BufferAttribute(uv,2));
    geometry.setAttribute("color",new T.BufferAttribute(shade,3));
    geometry.computeVertexNormals();
    geometry.computeBoundingBox();
    const box=geometry.boundingBox;
    if (Math.abs(box.max.y+base-ceiling)>.05 || Math.abs(box.min.x+radius+step/2)>.05 ||
        Math.abs(box.max.z-radius-step/2)>.05) throw Error("Unexpected terrain extents");
    const pixels=new Uint8Array((n+1)*n*4);
    const texture=new T.DataTexture(pixels,n+1,n);
    texture.colorSpace=T.SRGBColorSpace;
    texture.magFilter=texture.minFilter=T.NearestFilter;
    const material=new T.MeshStandardMaterial({vertexColors:true,map:texture,side:T.DoubleSide,roughness:1});
    // The contour coordinate comes from terrain elevation before applying display exaggeration.
    const isolines={value:1};
    material.onBeforeCompile=shader=>{
      shader.uniforms.showLines=isolines;
      shader.uniforms.datum={value:base};
      shader.uniforms.spacingM={value:interval(grid)};
      shader.vertexShader="varying float actualHeight; uniform float datum;\n"+
        shader.vertexShader.replace("#include <begin_vertex>",
          "#include <begin_vertex>\nactualHeight=position.y+datum;");
      shader.fragmentShader="varying float actualHeight; uniform float spacingM; uniform float showLines;\n"+
        shader.fragmentShader.replace("#include <color_fragment>",`#include <color_fragment>
          float heightLevel=actualHeight/spacingM;
          float closest=abs(fract(heightLevel+0.5)-0.5);
          float delta=max(fwidth(heightLevel),0.00001);
          float contour=(1.0-smoothstep(0.03,0.77,closest/delta))*smoothstep(0.00001,0.005,delta);
          diffuseColor.rgb*=1.0-0.37*contour*showLines*step(0.02,vMapUv.x);
        `);
    };
    const mesh=new T.Mesh(geometry,material);
    function paint(view,mask,contours) {
      isolines.value=contours?1:0;
      const values=colors(view,mask);
      for (let j=0;j<n;j++) {
        pixels.set([74,101,92,255],j*(n+1)*4);
        pixels.set(values.subarray(j*n*4,(j+1)*n*4),(j*(n+1)+1)*4);
      }
      texture.needsUpdate=true;
    }
    return {mesh,base,count,paint};
  }

  function spatial(index,engine,context,pick,move) {
    const {T,OrbitControls}=engine, canvas=el("map"+index), holder=el("space"+index);
    const renderer=new T.WebGLRenderer({canvas,context,antialias:true,alpha:true});
    renderer.setPixelRatio(Math.min(devicePixelRatio,2));
    const scene=new T.Scene(),camera=new T.OrthographicCamera(-1,1,1,-1,.1,90000);
    const controls=new OrbitControls(camera,canvas);
    controls.maxPolarAngle=Math.PI*.494;
    controls.maxZoom=10;
    controls.minZoom=.55;
    controls.enableDamping=false;
    controls.screenSpacePanning=true;
    const sun=new T.DirectionalLight(0xfff0d9,2.3);
    sun.position.set(-1,.97,-.74);
    const tile=new T.Group(),guides=new T.Group(),pins=new T.Group();
    scene.add(sun,new T.HemisphereLight(0xf4ffff,0x9fbcab,1.85),tile,guides,pins);
    const ray=new T.Raycaster();
    let terrain=null,study=null,scale=1,extent=0,tracking=false;
    const options={depthTest:false,depthWrite:false};
    function draw() {
      if (!terrain || !holder.clientWidth) return;
      renderer.render(scene,camera);
      const yaw=controls.getAzimuthalAngle();
      el("north"+index).style.transform="rotate("+Math.atan2(Math.sin(yaw),
        Math.cos(yaw)*Math.cos(controls.getPolarAngle()))+"rad)";
    }
    function resize() {
      const w=holder.clientWidth,h=holder.clientHeight;
      if (!w || !h) return;
      const aspect=w/h;
      // Both cameras must keep the same scale when an orbit crosses the low-view angle.
      const side=el("side").getAttribute("aria-pressed")==="true";
      const bound=Math.max(1165/aspect,(side?320:695)+extent*scale*(side ? .55 : .39));
      camera.left=-bound*aspect;
      camera.right=bound*aspect;
      camera.top=bound;
      camera.bottom=-bound;
      camera.updateProjectionMatrix();
      renderer.setSize(w,h,false);
      draw();
    }
    new ResizeObserver(resize).observe(holder);
    function set(position,zoom,target) {
      tracking=true;
      camera.position.fromArray(position);
      controls.target.fromArray(target);
      camera.zoom=zoom;
      controls.update();
      tracking=false;
      resize();
    }
    controls.addEventListener("change",()=>{
      if (tracking) return;
      draw();
      move(index,camera.position.toArray(),camera.zoom,controls.target.toArray());
    });
    function clear(group) {
      group.traverse(o=>{o.geometry?.dispose();o.material?.map?.dispose();o.material?.dispose();});
      group.clear();
    }
    function point(x,z) {
      return new T.Vector3(x,(ground(study.field,x,z)-terrain.base)*scale,z);
    }
    function stroke(vertices,color,opacity=1) {
      if (vertices.length<2) return;
      const geometry=new T.BufferGeometry().setFromPoints(vertices);
      const lines=new T.LineSegments(geometry,new T.LineBasicMaterial({...options,color,transparent:true,opacity}));
      lines.renderOrder=2;
      guides.add(lines);
    }
    function markersAtSite(visible) {
      clear(pins);
      const sphere=(v,size,color)=>{
        const mark=new T.Mesh(new T.SphereGeometry(size,18,12),new T.MeshBasicMaterial({...options,color}));
        mark.position.copy(v);
        mark.renderOrder=4;
        pins.add(mark);
      };
      const flag=(x,z,h,c)=>{
        const v=point(x,z);
        const pole=new T.Mesh(new T.CylinderGeometry(2.6,2.6,h,8),new T.MeshBasicMaterial({...options,color:c}));
        pole.position.copy(v);
        pole.position.y+=h/2;
        pole.renderOrder=3;
        pins.add(pole);
        sphere(v,9,c);
        v.y+=h;
        sphere(v,16,c);
      };
      if (visible) for (const m of markers(study.record)) flag(m.x,m.z,68,0xefbaff);
      flag(0,0,125,0xffffff);
    }
    function route(nodes,mask,paths) {
      clear(guides);
      if (mask) {
        const edge=[],run=[];
        for (const i of study.site.cell) {
          const x=east(i),z=south(i),half=step*.5;
          for (const d of [-1,1]) {
            if (study.site.mask[i+d]!==1) edge.push(point(x+half*d,z-half),point(x+half*d,z+half));
            if (study.site.mask[i+n*d]!==1) edge.push(point(x-half,z+half*d),point(x+half,z+half*d));
          }
        }
        stroke(edge,0xfff0c5);
        if (paths) {
          for (const i of study.site.upstream) {
            const j=study.field.below[i];
            if (j<0) continue;
            const a=point(east(i),south(i)),b=point(east(j),south(j));
            run.push(a,b);
            if (i%3===0) {
              const delta=a.clone().sub(b);
              for (const sign of [-1,1]) run.push(b,b.clone().add(new T.Vector3(
                delta.x*.35+sign*delta.z*.22,delta.y*.35,delta.z*.35-sign*delta.x*.22)));
            }
          }
          stroke(run,0x095f72,.74);
        }
      }
      const trace=[];
      for (let i=1;i<nodes.length;i++) {
        const a=nodes[i-1], b=nodes[i];
        trace.push(point(east(a),south(a)),point(east(b),south(b)));
      }
      stroke(trace,0x971c41);
      const mark=new T.Mesh(new T.SphereGeometry(16,16,12),new T.MeshBasicMaterial({...options,color:0xf95e78}));
      mark.position.copy(point(east(nodes[0]),south(nodes[0])));
      mark.renderOrder=6;
      guides.add(mark);
    }
    sampleClick(canvas,(x,y)=>{
      if (!terrain) return;
      ray.setFromCamera(new T.Vector2(2*x-1,1-2*y),camera);
      const hit=ray.intersectObject(terrain.mesh)[0];
      if (hit && Math.abs(hit.point.x)<=radius+step*.5 && Math.abs(hit.point.z)<=radius+step*.5)
        pick(square(hit.point.x/step+center,hit.point.z/step+center));
    });
    function show(s,probe,opts,shared) {
      const fresh=s.key!==study?.key;
      study=s;
      if (fresh) {
        clear(tile);
        terrain=surface(s,engine);
        tile.add(terrain.mesh);
        canvas.dataset.vertices=String(terrain.count);
      }
      scale=opts.height;
      extent=shared;
      tile.scale.y=scale;
      terrain.paint(s,opts.mask,opts.contours);
      markersAtSite(opts.features);
      route(report(index,s,probe),opts.mask,opts.paths);
      resize();
    }
    function reset() {
      clear(tile);clear(pins);clear(guides);
      terrain=study=null;
      renderer.clear();
    }
    return {show,set,reset};
  }

  async function mount(runtime) {
    const engine=await load(runtime);
    const states=[],flatViews=[],views=[],opts={height:2,mask:true,features:true,paths:true,contours:true};
    let pose=[[1320,1970,2110],1,[0,0,0]],probe=mid,plan=false;
    const canvases=[el("map0"),el("map1")];
    const contexts=canvases.map(c=>c.getContext("webgl2",{alpha:true,antialias:true}));
    const live=contexts.every(Boolean);
    const display=()=>{
      const extent=Math.max(0,...states.map(s=>(s.grid.high_dm-s.grid.low_dm)/10));
      for (const [i,study] of states.entries()) {
        const flatMode=!live||plan;
        el("map"+i).hidden=flatMode;
        el("flat"+i).hidden=!flatMode;
        el("north"+i).toggleAttribute("hidden",flatMode);
        if (flatMode) flatViews[i](study,probe,opts);
        else views[i].show(study,probe,opts,extent);
      }
    };
    function pick(index) {
      probe=index;
      el("probeX").value=String(index%n);
      el("probeZ").value=String(Math.floor(index/n));
      display();
    }
    for (const [i,c] of contexts.entries()) {
      flatViews.push(flat(i,pick));
      if (live) views.push(spatial(i,engine,c,pick,(source,...args)=>{
        pose=args;
        if (states.length===2) views[1-source].set(...args);
      }));
    }
    const update=()=>{for (const view of views) view.set(...pose);};
    function change(mode) {
      plan=mode==="flat";
      if (!plan) {
        pose=[mode==="side"?[0,580,2650]:[1320,1970,2110],1,[0,0,0]];
        update();
      }
      for (const name of ["oblique","side","flat"]) el(name).setAttribute("aria-pressed",String(name===mode));
      for (const id of ["zoomIn","zoomOut","height","paths","contours"]) el(id).disabled=plan;
      display();
    }
    for (const id of ["oblique","flat","side"]) el(id).onclick=()=>change(id);
    for (const [id,ratio] of [["zoomIn",1.24],["zoomOut",1/1.24]]) {
      el(id).onclick=()=>{pose[1]=clamp(pose[1]*ratio,.55,10);update();};
    }
    for (const id of ["mask","features","paths","height","contours"]) el(id).onchange=()=>{
      opts[id]=id==="height" ? Number(el(id).value) : el(id).checked;
      display();
    };
    el("probeX").oninput=el("probeZ").oninput=()=>pick(square(+el("probeX").value,+el("probeZ").value));
    el("centerProbe").onclick=()=>pick(mid);
    if (!live) {
      el("oblique").disabled=el("side").disabled=true;
      el("fallback").hidden=false;
    }
    change(live?"oblique":"flat");
    return {
      displayEngine:live?engine:null,
      show(cases) {
        if (states.length>cases.length && live) views[1].reset();
        const fresh=states[0]?.key!==cases[0].key;
        states.splice(0,states.length,...cases);
        el("view1").hidden=states.length<2;
        el("panes").classList.toggle("compare",states.length===2);
        if (fresh) {
          probe=mid;
          el("probeX").value=el("probeZ").value=String(center);
        }
        if (live) update();
        display();
      }
    };
  }
  return {mount,markers};
})();
