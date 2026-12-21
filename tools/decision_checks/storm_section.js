/* Idealized cross section and oblique view of one drainage span. Shape indicates equivalent storage only. */
const DrainView=(()=>{
  "use strict";
  const {el,fmt,mapNode}=Atlas;
  const stone="#8d9e88",dark="#0b3936",water="#29b4cf",threshold="#e88136";
  function bounds(g) {
    const length=g.length,s=g.grade/100,t=g.thickness/100,c=1/Math.hypot(1,s);
    const relief=s*length+t*c;
    // Preserve the horizontal run. Apply the same vertical stretch to grade and thickness.
    const exag=Math.max(1,.31*length/relief);
    const point=(u,h)=>[length*(u-.5)+s*c*h,(s*length*(.5-u)+c*(h-t/2))*exag];
    const top=h=>[point(0,h),point(1,h)];
    return {length,t,point,top,exag};
  }
  function project(g,reading,mark) {
    const {length,t,point,top,exag}=bounds(g);
    const svg=el("sliceMap"), h=reading.height;
    const xy=([x,y])=>[321+500*x/length,153-500*y/length];
    const polygon=(p,fill,opacity=1)=>mapNode("polygon",{
      points:p.map(q=>xy(q).join(",")).join(" "),fill,opacity});
    const stroke=(p,color,width,dash="")=>mapNode("polyline",{points:p.map(q=>xy(q).join(",")).join(" "),
      stroke:color,"stroke-width":width,"stroke-dasharray":dash,fill:"none"});
    const text=(x,y,str,anchor,color=dark)=>mapNode("text",{x,y,fill:color,"text-anchor":anchor,
      "font-size":17,"font-weight":600},str);
    const slab=(a,b)=>[...top(a),...top(b).reverse()];
    const wet=[point(0,0),point(.5,h),point(1,0)];
    svg.replaceChildren(polygon(slab(-length*.022/exag,0),"#365751"),
      polygon(slab(0,t),"#dbe3cc"));
    for (let i=1;i<=26;i++) svg.append(stroke([point(i/27,0),point(i/27,t)],stone,.7));
    svg.append(polygon(wet,water,.93),stroke([...top(0)],dark,2),stroke(top(t),"#778a68",2),
      stroke(wet,"#0c7992",2),stroke(top(mark),"#9e4e13",2.5,"9 6"));
    const [x,y]=xy(point(.5,h)),[x0,y0]=xy(point(.5,0));
    svg.append(stroke([point(.5,h),point(.5,0)],dark,2),
      mapNode("circle",{cx:x0,cy:y0,r:3,fill:dark}),
      mapNode("path",{d:"M"+x+" "+y+" V42",stroke:dark,"stroke-width":1.5,fill:"none"}),
      mapNode("circle",{cx:x,cy:y,r:4,fill:dark}),
      text(x,33,fmt(h*100,2)+" cm","middle"),text(66,33,"High end","start"),
      text(582,33,"Toe","end"),text(321,288,fmt(length)+" m horizontal","middle"));
    return exag;
  }

  function solid(engine) {
    const canvas=el("sliceCanvas"),context=engine&&canvas.getContext("webgl2",{alpha:true,antialias:true});
    if (!context) return null;
    const {T,OrbitControls}=engine;
    const renderer=new T.WebGLRenderer({canvas,context,alpha:true,antialias:true});
    renderer.setPixelRatio(Math.min(devicePixelRatio,2));
    const camera=new T.OrthographicCamera(-1,1,1,-1,.01,3000);
    camera.position.set(46,34,85);
    const orbit=new OrbitControls(camera,canvas);
    orbit.enablePan=false;
    orbit.maxPolarAngle=.54*Math.PI;
    orbit.minZoom=.55;
    orbit.maxZoom=4;
    orbit.update();
    orbit.saveState();
    const view=new T.Scene(), group=new T.Group();
    const sun=new T.DirectionalLight(0xfff9e3,2.1);
    sun.position.set(1,2,2);
    view.add(sun,new T.HemisphereLight(0xfdffff,0xaebdb1,1.7),group);
    const draw=()=>renderer.render(view,camera);
    const resize=()=>{
      const w=canvas.clientWidth,h=canvas.clientHeight;
      if (!w||!h) return;
      const side=Math.max(14*h/w,9);
      Object.assign(camera,{left:-side*w/h,right:side*w/h,top:side,bottom:-side});
      camera.updateProjectionMatrix();
      renderer.setSize(w,h,false);
      draw();
    };
    orbit.addEventListener("change",draw);
    new ResizeObserver(resize).observe(canvas);
    let wet=null, shape=null;
    function prism(ring,depth,color,roughness=.8) {
      const geo=new T.ExtrudeGeometry(new T.Shape(ring.map(([x,y])=>new T.Vector2(x,y))),
        {depth,bevelEnabled:false});
      geo.translate(0,0,-depth/2);
      const mesh=new T.Mesh(geo,new T.MeshStandardMaterial({color,roughness,side:T.DoubleSide}));
      group.add(mesh);
      return mesh;
    }
    function stroke(points,color) {
      const geo=new T.BufferGeometry().setFromPoints(points.map(p=>new T.Vector3(...p)));
      group.add(new T.Line(geo,new T.LineBasicMaterial({color})));
    }
    function show(g,reading,mark) {
      const {length,t,point,top,exag}=bounds(g);
      const depth=length*.44;
      const tag=[length,t,g.grade,mark].join("/");
      if (shape!==tag) {
        shape=tag;
        for (const obj of [...group.children]) {
          group.remove(obj);
          obj.geometry.dispose();
          obj.material.dispose();
        }
        group.scale.setScalar(21/length);
        wet=null;
        const slab=(a,b)=>[...top(a),...top(b).reverse()];
        const width=.035*length/exag;
        prism(slab(-2.2*width,-.24*width),depth,"#997552");
        prism(slab(-.24*width,0),depth,"#263e42");
        // A narrow back face and open front leave the liquid wedge visible. Wireframe edges show capacity.
        const back=prism(slab(0,t),depth*.025,stone);
        back.position.z=-depth*.4875;
        for (const z of [-.5,.5]) {
          stroke([...slab(0,t),point(0,0)].map(p=>[...p,z*depth]),"#d2e2cf");
          stroke(top(mark).map(p=>[...p,z*depth*1.004]),threshold);
        }
        for (let i=0;i<=10;i++) {
          const p=point(i/10,t);
          stroke([[...p,-depth/2],[...p,depth/2]],"#a3b7a7");
        }
        for (const i of [0,1]) {
          const p=point(i,0);
          stroke([[...p,-depth/2],[...p,depth/2]],"#e7f0da");
        }
      }
      if (wet) {group.remove(wet);wet.geometry.dispose();wet.material.dispose();wet=null;}
      if (reading.height>0) wet=prism([point(0,0),point(.5,reading.height),point(1,0)],depth,water,.28);
      canvas.dataset.height=String(reading.height);
      resize();
      return exag;
    }
    return {show,reset(){orbit.reset();resize();}};
  }
  return {project,solid};
})();
