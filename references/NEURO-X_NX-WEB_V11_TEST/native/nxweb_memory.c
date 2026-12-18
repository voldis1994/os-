#include "nxweb_memory.h"
static uint32_t le32(const uint8_t *p) {
 return (uint32_t)p[0] | ((uint32_t)p[1]<<8) | ((uint32_t)p[2]<<16) | ((uint32_t)p[3]<<24);
}
static int field(const uint8_t *p,size_t n,size_t *off,const uint8_t **s,size_t *len){
 if (*off>n || n-*off<4) return 0;
 *len=le32(p+*off); *off+=4;
 if (*len>n-*off) return 0;
 *s=p+*off; *off+=*len; return 1;
}
int nxweb_visit(const uint8_t *p,size_t n,nx_verify verify,nx_visit visit,void *ctx){
 if(!p || !verify || !visit || n<48 || p[0]!='N'||p[1]!='X'||p[2]!='W'||p[3]!='1')return -1;
 size_t base=le32(p+4), payload=le32(p+8);
 if(base>n-44 || payload!=n-44-base || payload<4) return -1;
 if(!verify(p+44,n-44,p+12))return -1;
 const uint8_t *q=p+44+base;
 uint32_t count=le32(q); if(count>0x7fffffffu || count>(payload-4)/8) return -1;
 /* Validate whole block before exposing any record. */
 for(int pass=0;pass<2;pass++){
  size_t pos=4;
  for(uint32_t i=0;i<count;i++){
   const uint8_t *url,*text;size_t u,t;
   if(!field(q,payload,&pos,&url,&u)||!field(q,payload,&pos,&text,&t))return -1;
   if(pass && !visit(url,u,text,t,ctx))return -2;
  }
  if(pos!=payload)return -1;
 }
 return (int)count;
}
