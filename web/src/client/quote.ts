import { mountAll } from "./reveal";

mountAll({ quote: () => import("./bench") });
