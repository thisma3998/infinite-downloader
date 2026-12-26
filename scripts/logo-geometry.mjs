// Source unique du logo. Générer les fichiers dérivés avec : npm run logo
// Logo « ruban » : infini d'un seul tenant, épaisseur variable, un brin passe au-dessus de l'autre.
// Repère centré sur le croisement (0,0). Tout est en formes pleines, sans masque : utilisable sur n'importe quel fond.
const S0=[[0,0],[-13,-11.5],[-24,-24],[-38,-24]],S1=[[-38,-24],[-51.5,-24],[-62,-13.3],[-62,0]];
const fy=s=>s.map(([x,y])=>[x,-y]).reverse(),mx=s=>s.map(([x,y])=>[-x,y]);
const segs=[S0,S1,fy(S1),fy(S0)];const all=[...segs,...segs.map(mx)];
const bz=(s,t)=>{const u=1-t;return[0,1].map(k=>u*u*u*s[0][k]+3*u*u*t*s[1][k]+3*u*t*t*s[2][k]+t*t*t*s[3][k])};
const pts=[];all.forEach((s,i)=>{for(let j=i?1:0;j<=400;j++)pts.push(bz(s,j/400))});
const len=[0];for(let i=1;i<pts.length;i++)len.push(len[i-1]+Math.hypot(pts[i][0]-pts[i-1][0],pts[i][1]-pts[i-1][1]));
const LT=len[len.length-1];
const at=s=>{let a=0,b=len.length-1;while(b-a>1){const m=(a+b)>>1;len[m]<=s?a=m:b=m}const t=(s-len[a])/(len[b]-len[a]||1);return[0,1].map(k=>pts[a][k]+(pts[b][k]-pts[a][k])*t)};
const nor=s=>{const a=at(Math.max(0,s-.05)),b=at(Math.min(LT,s+.05)),d=Math.hypot(b[0]-a[0],b[1]-a[1]);return[-(b[1]-a[1])/d,(b[0]-a[0])/d]};
const n=v=>+v.toFixed(2),P=p=>n(p[0])+' '+n(p[1]);
const smooth=(q)=>{let o='';for(let i=0;i<q.length-1;i++){const a=q[Math.max(0,i-1)],b=q[i],c=q[i+1],d=q[Math.min(q.length-1,i+2)];o+=` C${P([b[0]+(c[0]-a[0])/6,b[1]+(c[1]-a[1])/6])} ${P([c[0]-(d[0]-b[0])/6,c[1]-(d[1]-b[1])/6])} ${P(c)}`}return o};
// bande entre deux décalages lo(s) et hi(s)
const band=(s0,s1,lo,hi,step=3)=>{const N=Math.max(4,Math.round((s1-s0)/step)),A=[],B=[];for(let i=0;i<=N;i++){const s=s0+(s1-s0)*i/N,p=at(s),v=nor(s);A.push([p[0]+v[0]*lo(s),p[1]+v[1]*lo(s)]);B.push([p[0]+v[0]*hi(s),p[1]+v[1]*hi(s)])}B.reverse();return'M'+P(A[0])+smooth(A)+' L'+P(B[0])+smooth(B)+'Z'};
const H=LT/2,ss=t=>{t=Math.max(0,Math.min(1,t));return t*t*(3-2*t)};
// épaisseur : fine au croisement, pleine sur l'extérieur des boucles
const wid=(min,max)=>s=>{const u=(s%H)/H;return min+(max-min)*Math.sin(Math.PI*u)**1.5};
const ruban=({min,max,gap})=>{const w=wid(min,max);return band(gap,LT-gap,s=>-w(s)/2,s=>w(s)/2)};
// sillon effilé : g = largeur maximale, de s0 à s1, off = position dans l'épaisseur
const sillon=(s0,s1,g,off,openA)=>band(s0,s1,s=>off(s)-g(s)/2,s=>off(s)+g(s)/2,2);
const rond=(x0,y0,x1,y1)=>`M${n(x0)} ${n(y0)}L${n(x1)} ${n(y1)}`;
// flèche tissée : interrompue par le brin du dessus
const fleche=(top,tip,hw,cut)=>rond(0,top,0,-cut)+rond(0,cut,0,tip)+`M${-hw} ${n(tip-hw)}L0 ${tip}L${hw} ${n(tip-hw)}`;
export { LT, H, ss, wid, ruban, sillon, band, rond, fleche };
